// What M1 Pockets remembers of one world: its containers, their contents and the locked slots,
// and the file they are kept in. No engine types.
//
// The file is text, one container a line, the oldest first:
//   m1_pockets 1
//   seed -4172144997902289642
//   locks 41
//   chest minecraft:overworld/c6195f1f2a1d2a56 10 64 -3 11 64 -3 minecraft:coal=64 minecraft:stick=3
// The dimension has the level's seed after it, as the worlds behind one address share names.
// The second position is a double chest's other half, `-` for anything else.

use std::fmt::Write as _;
use std::fs;
use std::io::{ErrorKind, Read as _};
use std::path::Path;

pub type Pos = [i32; 3];

/// Containers kept for a world. The one closed longest ago makes way for a new one.
pub const MAX_PLACES: usize = 512;
/// A longer file is not one of ours: the fullest world stays far below it.
const MAX_FILE: u64 = 4 << 20;
const HEADER: &str = "m1_pockets 1";
/// A container is forgotten once its block was gone for this many ticks: a server takes a while
/// to refuse a break that the client already showed.
const GONE_TICKS: u32 = 40;

/// The blocks whose contents are remembered.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Chest,
    TrappedChest,
    CopperChest,
    EnderChest,
    Barrel,
    ShulkerBox,
    Hopper,
    Dispenser,
    Dropper,
}

const KINDS: [(Kind, &str); 9] = [
    (Kind::Chest, "chest"),
    (Kind::TrappedChest, "trapped_chest"),
    (Kind::CopperChest, "copper_chest"),
    (Kind::EnderChest, "ender_chest"),
    (Kind::Barrel, "barrel"),
    (Kind::ShulkerBox, "shulker_box"),
    (Kind::Hopper, "hopper"),
    (Kind::Dispenser, "dispenser"),
    (Kind::Dropper, "dropper"),
];

impl Kind {
    /// The kind of block `name`. A copper chest stays one as it weathers or is waxed.
    pub fn of_block(name: &str) -> Option<Self> {
        let name = name.strip_prefix("minecraft:")?;
        if name.ends_with("copper_chest") {
            return Some(Self::CopperChest);
        }
        if name.ends_with("shulker_box") {
            return Some(Self::ShulkerBox);
        }
        Self::of_word(name)
    }

    fn of_word(word: &str) -> Option<Self> {
        KINDS.iter().find(|(_, w)| *w == word).map(|(kind, _)| *kind)
    }

    fn word(self) -> &'static str {
        KINDS.iter().find(|(kind, _)| *kind == self).map_or("", |(_, word)| word)
    }

    pub fn is_chest(self) -> bool {
        matches!(self, Self::Chest | Self::TrappedChest | Self::CopperChest | Self::EnderChest)
    }

    /// The slots its menu has; `double` for a double chest.
    pub fn slots(self, double: bool) -> usize {
        match self {
            Self::Hopper => 5,
            Self::Dispenser | Self::Dropper => 9,
            _ if double => 54,
            _ => 27,
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Place {
    pub kind: Kind,
    pub dimension: String,
    pub at: Pos,
    /// A double chest's other half.
    pub other: Option<Pos>,
    /// Item ids with how many of each there are.
    pub items: Vec<(String, u32)>,
    /// When the block was first seen to be gone.
    gone: Option<u32>,
}

impl Place {
    pub fn new(kind: Kind, dimension: &str, at: Pos, other: Option<Pos>) -> Self {
        Self { kind, dimension: dimension.to_owned(), at, other, items: Vec::new(), gone: None }
    }

    /// Counts `count` more of `item`.
    pub fn add(&mut self, item: &str, count: u32) {
        match self.items.iter_mut().find(|(id, _)| id == item) {
            Some((_, sum)) => *sum = sum.saturating_add(count),
            None => self.items.push((item.to_owned(), count)),
        }
    }

    fn holds(&self, item: &str) -> u32 {
        self.items.iter().find(|(id, _)| id == item).map_or(0, |(_, count)| *count)
    }

    fn blocks(&self) -> impl Iterator<Item = Pos> + '_ {
        std::iter::once(self.at).chain(self.other)
    }

    fn overlaps(&self, other: &Self) -> bool {
        self.dimension == other.dimension && self.blocks().any(|at| other.blocks().any(|b| b == at))
    }

    /// Whether the world still has its blocks. `look` gives the kind of the block at a position,
    /// or none where no chunk is loaded.
    fn there(&self, look: &impl Fn(Pos) -> Option<Option<Kind>>) -> Option<bool> {
        let mut known = false;
        for at in self.blocks() {
            match look(at) {
                Some(kind) if kind != Some(self.kind) => return Some(false),
                Some(_) => known = true,
                None => {}
            }
        }
        known.then_some(true)
    }

    /// The corners of the box around it.
    pub fn bounds(&self) -> [[f64; 3]; 2] {
        // A chest is a pixel narrower on each side and two lower than its block.
        let (side, top) = if self.kind.is_chest() { (1.0 / 16.0, 14.0 / 16.0) } else { (0.0, 1.0) };
        let other = self.other.unwrap_or(self.at);
        let low = |i: usize| f64::from(self.at[i].min(other[i]));
        let high = |i: usize| f64::from(self.at[i].max(other[i]));
        // A little outside its faces, so that the lines don't fight with them.
        const OUT: f64 = 0.02;
        [
            [low(0) + side - OUT, low(1) - OUT, low(2) + side - OUT],
            [high(0) + 1.0 - side + OUT, high(1) + top + OUT, high(2) + 1.0 - side + OUT],
        ]
    }

    fn distance(&self, from: [f64; 3]) -> f64 {
        let [min, max] = self.bounds();
        let away = |i: usize| (min[i] + max[i]) / 2.0 - from[i];
        (away(0).powi(2) + away(1).powi(2) + away(2).powi(2)).sqrt()
    }
}

/// A place that holds what was searched for.
#[derive(Clone, Debug, PartialEq)]
pub struct Found {
    pub bounds: [[f64; 3]; 2],
    pub count: u32,
    pub chest: bool,
}

#[derive(Debug, Default, PartialEq)]
pub struct Memory {
    places: Vec<Place>,
    /// The locked slots' bits.
    pub locks: u64,
    /// The seed of the world this is of, once known.
    pub seed: Option<i64>,
    /// The place `checkup` looks at next.
    next: usize,
}

impl Memory {
    pub fn places(&self) -> &[Place] {
        &self.places
    }

    /// Takes this for the world of `seed`. A folder's old memory is dropped when another world has
    /// been made in its place.
    pub fn settle(&mut self, seed: i64) {
        if self.seed.is_some_and(|old| old != seed) {
            *self = Self::default();
        }
        self.seed = Some(seed);
    }

    /// Remembers a container that closed, in place of what was known at its blocks. An empty one
    /// is only forgotten. Every ender chest has the same contents, so they all change together.
    pub fn remember(&mut self, place: Place) {
        self.places.retain(|old| !old.overlaps(&place));
        if place.kind == Kind::EnderChest {
            if place.items.is_empty() {
                self.places.retain(|old| old.kind != Kind::EnderChest);
            }
            for old in self.places.iter_mut().filter(|old| old.kind == Kind::EnderChest) {
                old.items.clone_from(&place.items);
            }
        }
        if place.items.is_empty() {
            return;
        }
        if self.places.len() >= MAX_PLACES {
            self.places.remove(0);
        }
        self.places.push(place);
    }

    /// Looks at up to `most` places of `dimension`, in turn from one call to the next, and
    /// forgets those whose blocks are gone. True when it forgot any.
    pub fn checkup(
        &mut self,
        now: u32,
        dimension: &str,
        most: usize,
        look: impl Fn(Pos) -> Option<Option<Kind>>,
    ) -> bool {
        let mut forgot = false;
        for _ in 0..most.min(self.places.len()) {
            if self.next >= self.places.len() {
                self.next = 0;
            }
            let Some(place) = self.places.get_mut(self.next) else {
                break;
            };
            if place.dimension == dimension && let Some(there) = place.there(&look) {
                if there {
                    place.gone = None;
                } else if now.wrapping_sub(*place.gone.get_or_insert(now)) >= GONE_TICKS {
                    self.places.remove(self.next);
                    forgot = true;
                    continue;
                }
            }
            self.next += 1;
        }
        forgot
    }

    /// The places within `reach` of `from` that hold `item`, the nearest first. All ender chests
    /// share their contents, so only the nearest counts.
    pub fn find(
        &self,
        item: &str,
        dimension: &str,
        from: [f64; 3],
        reach: f64,
        look: impl Fn(Pos) -> Option<Option<Kind>>,
    ) -> Vec<Found> {
        let mut near: Vec<(f64, &Place)> = self
            .places
            .iter()
            .filter(|p| p.dimension == dimension && p.holds(item) > 0)
            .map(|p| (p.distance(from), p))
            .filter(|(away, p)| *away <= reach && p.there(&look) != Some(false))
            .collect();
        near.sort_by(|a, b| a.0.total_cmp(&b.0));
        let mut ender = false;
        near.retain(|(_, p)| p.kind != Kind::EnderChest || !std::mem::replace(&mut ender, true));
        near.into_iter()
            .map(|(_, p)| Found {
                bounds: p.bounds(),
                count: p.holds(item),
                chest: p.kind.is_chest(),
            })
            .collect()
    }

    fn write(&self) -> String {
        let mut out = format!("{HEADER}\n");
        if let Some(seed) = self.seed {
            let _ = writeln!(out, "seed {seed}");
        }
        let _ = writeln!(out, "locks {}", self.locks);
        for p in self.places.iter().filter(|p| is_id(&p.dimension)) {
            let [x, y, z] = p.at;
            let _ = write!(out, "{} {} {x} {y} {z}", p.kind.word(), p.dimension);
            match p.other {
                Some([x, y, z]) => {
                    let _ = write!(out, " {x} {y} {z}");
                }
                None => out.push_str(" -"),
            }
            for (item, count) in p.items.iter().filter(|(item, _)| is_id(item)) {
                let _ = write!(out, " {item}={count}");
            }
            out.push('\n');
        }
        out
    }

    /// None when it is not a file of this format. A line that can't be read is left out.
    fn read(text: &str) -> Option<Self> {
        let mut lines = text.lines();
        if lines.next()? != HEADER {
            return None;
        }
        let mut memory = Self::default();
        for line in lines {
            if let Some(locks) = line.strip_prefix("locks ") {
                memory.locks = locks.trim().parse().unwrap_or(0);
            } else if let Some(seed) = line.strip_prefix("seed ") {
                memory.seed = seed.trim().parse().ok();
            } else if let Some(place) = read_place(line) {
                memory.places.push(place);
            }
        }
        let extra = memory.places.len().saturating_sub(MAX_PLACES);
        memory.places.drain(..extra);
        Some(memory)
    }

    /// What `path` holds; nothing yet when there is no such file.
    pub fn load(path: &Path) -> Result<Self, String> {
        let file = match fs::File::open(path) {
            Ok(file) => file,
            Err(e) if e.kind() == ErrorKind::NotFound => return Ok(Self::default()),
            Err(e) => return Err(e.to_string()),
        };
        let mut text = String::new();
        let size = file.take(MAX_FILE + 1).read_to_string(&mut text).map_err(|e| e.to_string())?;
        if size as u64 > MAX_FILE {
            return Err("the file is too long".to_owned());
        }
        Self::read(&text).ok_or_else(|| "not a file this version can read".to_owned())
    }

    /// Writes all of it beside `path` first, so that a crash leaves the old file whole.
    pub fn save(&self, path: &Path) -> std::io::Result<()> {
        if let Some(dir) = path.parent() {
            fs::create_dir_all(dir)?;
        }
        let new = path.with_extension("new");
        fs::write(&new, self.write())?;
        fs::rename(&new, path)
    }
}

/// `dimension` as places keep it.
pub fn level_key(dimension: &str, seed: i64) -> String {
    format!("{dimension}/{seed:016x}")
}

fn read_place(line: &str) -> Option<Place> {
    let mut words = line.split(' ');
    let kind = Kind::of_word(words.next()?)?;
    let dimension = words.next().filter(|d| is_id(d))?;
    let number = |word: Option<&str>| word?.parse::<i32>().ok();
    let at = [number(words.next())?, number(words.next())?, number(words.next())?];
    let other = match words.next()? {
        "-" => None,
        x => Some([number(Some(x))?, number(words.next())?, number(words.next())?]),
    };
    let mut place = Place::new(kind, dimension, at, other);
    for word in words {
        if let Some((item, count)) = word.split_once('=')
            && is_id(item)
            && let Ok(count) = count.parse()
        {
            place.add(item, count);
        }
    }
    (!place.items.is_empty()).then_some(place)
}

/// Whether `text` is a plain id, which can't break a line of the file.
fn is_id(text: &str) -> bool {
    !text.is_empty()
        && text.bytes().all(|b| b.is_ascii_alphanumeric() || b"_-./:".contains(&b))
}

/// The file name for a world: its save folder or server address made plain, and a number from
/// all of it, as two names can look the same once they are plain.
pub fn file_name(server: bool, name: &str) -> String {
    let plain: String = name
        .chars()
        .take(40)
        .map(|c| if c.is_ascii_alphanumeric() { c.to_ascii_lowercase() } else { '_' })
        .collect();
    // FNV-1a.
    let number = name.bytes().fold(0xCBF2_9CE4_8422_2325_u64, |hash, byte| {
        (hash ^ u64::from(byte)).wrapping_mul(0x100_0000_01B3)
    });
    format!("{}_{plain}_{number:016x}.txt", if server { "server" } else { "world" })
}

#[cfg(test)]
mod tests {
    use super::*;

    const HOME: &str = "minecraft:overworld";

    fn place(kind: Kind, at: Pos, other: Option<Pos>, items: &[(&str, u32)]) -> Place {
        let mut place = Place::new(kind, HOME, at, other);
        for (item, count) in items {
            place.add(item, *count);
        }
        place
    }

    fn chest(x: i32, items: &[(&str, u32)]) -> Place {
        place(Kind::Chest, [x, 64, 0], None, items)
    }

    fn all_there(_: Pos) -> Option<Option<Kind>> {
        None
    }

    fn counts(memory: &Memory, item: &str) -> Vec<u32> {
        let found = memory.find(item, HOME, [0.0, 64.0, 0.0], 64.0, all_there);
        found.into_iter().map(|f| f.count).collect()
    }

    #[test]
    fn blocks_have_the_right_kind() {
        let kind = |name: &str| Kind::of_block(name);
        assert_eq!(kind("minecraft:chest"), Some(Kind::Chest));
        assert_eq!(kind("minecraft:trapped_chest"), Some(Kind::TrappedChest));
        assert_eq!(kind("minecraft:waxed_oxidized_copper_chest"), Some(Kind::CopperChest));
        assert_eq!(kind("minecraft:light_blue_shulker_box"), Some(Kind::ShulkerBox));
        assert_eq!(kind("minecraft:barrel"), Some(Kind::Barrel));
        for other in ["minecraft:stone", "minecraft:furnace", "minecraft:air", "mymod:chest", "chest"] {
            assert_eq!(kind(other), None, "{other}");
        }
        for (kind, word) in KINDS {
            assert_eq!((kind.word(), Kind::of_word(word)), (word, Some(kind)));
        }
        assert_eq!((Kind::Chest.slots(true), Kind::Chest.slots(false)), (54, 27));
        assert_eq!((Kind::Hopper.slots(false), Kind::Dropper.slots(false)), (5, 9));
    }

    #[test]
    fn closing_again_replaces_what_was_known() {
        let mut memory = Memory::default();
        memory.remember(chest(1, &[("minecraft:coal", 64), ("minecraft:coal", 3)]));
        assert_eq!(counts(&memory, "minecraft:coal"), [67]);
        memory.remember(chest(1, &[("minecraft:coal", 5)]));
        assert_eq!(counts(&memory, "minecraft:coal"), [5]);
        // Another chest joins it, and is the one that was clicked.
        memory.remember(place(
            Kind::Chest,
            [2, 64, 0],
            Some([1, 64, 0]),
            &[("minecraft:coal", 9)],
        ));
        assert_eq!((memory.places().len(), counts(&memory, "minecraft:coal")), (1, vec![9]));
        // Emptied.
        memory.remember(chest(1, &[]));
        assert!(memory.places().is_empty());
    }

    #[test]
    fn the_same_spot_in_another_dimension_is_another_chest() {
        let mut memory = Memory::default();
        memory.remember(chest(1, &[("minecraft:coal", 1)]));
        let mut nether = chest(1, &[("minecraft:coal", 2)]);
        nether.dimension = "minecraft:the_nether".to_owned();
        memory.remember(nether);
        assert_eq!((memory.places().len(), counts(&memory, "minecraft:coal")), (2, vec![1]));
    }

    #[test]
    fn the_oldest_makes_way() {
        let mut memory = Memory::default();
        for x in 0..MAX_PLACES as i32 + 3 {
            memory.remember(chest(x, &[("minecraft:coal", 1)]));
        }
        assert_eq!(memory.places().len(), MAX_PLACES);
        assert_eq!(memory.places()[0].at, [3, 64, 0]);
    }

    #[test]
    fn a_search_goes_by_distance_and_reach() {
        let mut memory = Memory::default();
        for (x, count) in [(60, 60), (10, 10), (-30, 30), (80, 80)] {
            memory.remember(chest(x, &[("minecraft:coal", count), ("minecraft:stick", 1)]));
        }
        assert_eq!(counts(&memory, "minecraft:coal"), [10, 30, 60]);
        assert!(counts(&memory, "minecraft:iron_ingot").is_empty());
        let gone = |at: Pos| (at[0] == 10).then_some(None);
        let found = memory.find("minecraft:coal", HOME, [0.0, 64.0, 0.0], 64.0, gone);
        assert_eq!(found.iter().map(|f| f.count).collect::<Vec<_>>(), [30, 60]);
    }

    #[test]
    fn ender_chests_share_and_count_once() {
        let ender = |x: i32, items: &[(&str, u32)]| place(Kind::EnderChest, [x, 64, 0], None, items);
        let mut memory = Memory::default();
        memory.remember(ender(5, &[("minecraft:elytra", 1)]));
        memory.remember(ender(9, &[("minecraft:elytra", 2)]));
        assert_eq!(memory.places().len(), 2);
        assert_eq!(counts(&memory, "minecraft:elytra"), [2]);
        memory.remember(ender(20, &[]));
        assert!(memory.places().is_empty());
    }

    #[test]
    fn a_block_that_is_gone_is_forgotten_after_a_while() {
        let mut memory = Memory::default();
        memory.remember(place(
            Kind::Chest,
            [0, 64, 0],
            Some([1, 64, 0]),
            &[("minecraft:coal", 1)],
        ));
        let whole = |_: Pos| Some(Some(Kind::Chest));
        let half = |at: Pos| Some((at[0] == 0).then_some(Kind::Chest));
        assert!(!memory.checkup(0, HOME, 4, whole));
        // A break the server refused.
        assert!(!memory.checkup(10, HOME, 4, half));
        assert!(!memory.checkup(20, HOME, 4, whole));
        assert!(!memory.checkup(60, HOME, 4, half));
        assert!(!memory.checkup(99, "minecraft:the_nether", 4, half));
        assert!(!memory.checkup(99, HOME, 4, half));
        // Out of sight, nothing is known.
        assert!(!memory.checkup(100, HOME, 4, |_| None));
        assert!(memory.checkup(101, HOME, 4, half));
        assert!(memory.places().is_empty());
        assert!(!memory.checkup(102, HOME, 4, half));
    }

    #[test]
    fn checkups_take_turns() {
        let mut memory = Memory::default();
        for x in 0..10 {
            memory.remember(chest(x, &[("minecraft:coal", 1)]));
        }
        let odd = |at: Pos| Some((at[0] % 2 == 0).then_some(Kind::Chest));
        for tick in 0..60 {
            memory.checkup(tick, HOME, 3, odd);
        }
        let left: Vec<i32> = memory.places().iter().map(|p| p.at[0]).collect();
        assert_eq!(left, [0, 2, 4, 6, 8]);
    }

    #[test]
    fn a_file_reads_back_as_it_was() {
        let mut memory = Memory { locks: 1 << 40 | 5, ..Memory::default() };
        memory.remember(chest(-7, &[("minecraft:coal", 64), ("mymod:thing/a", 1)]));
        memory.remember(place(
            Kind::Barrel,
            [i32::MAX, -64, i32::MIN],
            None,
            &[("minecraft:stick", u32::MAX)],
        ));
        memory.remember(place(Kind::Chest, [1, 2, 3], Some([1, 2, 4]), &[("a:b", 1)]));
        let text = memory.write();
        assert_eq!(Memory::read(&text), Some(memory));
        assert!(text.contains("chest minecraft:overworld 1 2 3 1 2 4 a:b=1\n"));
    }

    #[test]
    fn a_damaged_file_loses_only_its_bad_lines() {
        let text = "m1_pockets 1\nlocks x\nchest minecraft:overworld 1 2\nrubbish\n\n\
            chest minecraft:overworld 1 2 3 - minecraft:coal=4 = minecraft:stick=x\n\
            chest minecraft:overworld 1 2 9 -\nchest minecraft:overworld 99999999999 2 3 - a:b=1\n";
        let memory = Memory::read(text).unwrap();
        assert_eq!((memory.locks, memory.places().len()), (0, 1));
        assert_eq!(memory.places()[0].items, [("minecraft:coal".to_owned(), 4)]);
        assert!(Memory::read("").is_none() && Memory::read("m1_pockets 2\n").is_none());
    }

    #[test]
    fn odd_ids_never_reach_the_file() {
        let mut memory = Memory::default();
        memory.remember(chest(0, &[("a b\nchest", 1), ("minecraft:coal", 2)]));
        let read = Memory::read(&memory.write()).unwrap();
        assert_eq!(read.places()[0].items, [("minecraft:coal".to_owned(), 2)]);
    }

    #[test]
    fn saves_and_loads() {
        let dir = std::env::temp_dir().join(format!("m1_pockets_test_{}", std::process::id()));
        let path = dir.join("worlds").join(file_name(false, "New World"));
        assert_eq!(Memory::load(&path), Ok(Memory::default()));
        let mut memory = Memory { locks: 3, ..Memory::default() };
        memory.save(&path).unwrap();
        memory.remember(chest(1, &[("minecraft:coal", 1)]));
        memory.save(&path).unwrap();
        assert_eq!(Memory::load(&path), Ok(memory));
        assert_eq!(fs::read_dir(dir.join("worlds")).unwrap().count(), 1);
        fs::write(&path, "something else").unwrap();
        assert!(Memory::load(&path).is_err());
        fs::write(&path, vec![b' '; MAX_FILE as usize + 1]).unwrap();
        assert!(Memory::load(&path).is_err());
        fs::remove_file(&path).unwrap();
        fs::remove_dir(dir.join("worlds")).unwrap();
        fs::remove_dir(&dir).unwrap();
    }

    #[test]
    fn file_names_are_plain_and_differ() {
        let name = file_name(true, "play.example.com:25565");
        assert!(name.starts_with("server_play_example_com_25565_") && name.ends_with(".txt"));
        assert_ne!(file_name(false, "World"), file_name(false, "world"));
        assert_ne!(file_name(false, "a/b"), file_name(false, "a_b"));
        assert_ne!(file_name(false, "x"), file_name(true, "x"));
        let odd = file_name(false, "../../\u{4E16}\u{754C}");
        assert!(odd.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'.'));
        assert!(!odd.contains(".."));
    }

    #[test]
    fn boxes_fit_their_blocks() {
        let [min, max] = place(Kind::Chest, [1, 64, 0], Some([0, 64, 0]), &[]).bounds();
        assert!(min[0] > 0.0 && max[0] < 2.0 && max[0] - min[0] > 1.8 && max[1] < 65.0);
        let [min, max] = place(Kind::Barrel, [0, 0, 0], None, &[]).bounds();
        assert!(min[1] < 0.0 && max[1] > 1.0);
    }

    #[test]
    fn worlds_are_told_apart_by_their_seed() {
        let key = level_key("minecraft:overworld", -2);
        assert_eq!(key, "minecraft:overworld/fffffffffffffffe");
        let mut memory = Memory::default();
        memory.settle(-2);
        memory.locks = 5;
        let mut place = Place::new(Kind::Barrel, &key, [1, 2, 3], None);
        place.add("minecraft:coal", 4);
        memory.remember(place);
        let mut read = Memory::read(&memory.write()).unwrap();
        assert_eq!(read, memory);
        read.settle(-2);
        assert_eq!(read, memory);
        // Another world's block at the same place says nothing about this one's.
        let other = level_key("minecraft:overworld", 7);
        for now in 0..100 {
            assert!(!read.checkup(now, &other, 4, |_| Some(None)));
        }
        read.settle(7);
        assert!(read.places().is_empty() && read.locks == 0);
    }
}
