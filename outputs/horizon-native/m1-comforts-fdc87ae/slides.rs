// Item icons sliding between slots: which stack went where since the last frame, and where its
// icon is now. No engine types. Slots are only ever compared, never written.

pub const SLIDE_MS: f64 = 120.0;

/// What a slide needs to know of an item stack.
pub trait Stack: Clone {
    fn count(&self) -> u32;
    /// The same item with the same components, whatever the counts.
    fn same(&self, other: &Self) -> bool;
    fn with_count(&self, count: u32) -> Self;
}

/// Cubic ease-out of `t` in 0..=1: fast away from the old slot, slow into the new one.
pub fn ease_out(t: f64) -> f64 {
    let left = 1.0 - t.clamp(0.0, 1.0);
    1.0 - left * left * left
}

/// A slot whose content differs from the last frame's.
pub struct Change<S> {
    pub slot: usize,
    pub old: Option<S>,
    pub new: Option<S>,
}

impl<S: Stack> Change<S> {
    fn lost(&self) -> u32 {
        match (&self.old, &self.new) {
            (Some(old), Some(new)) if old.same(new) => old.count().saturating_sub(new.count()),
            (Some(old), _) => old.count(),
            (None, _) => 0,
        }
    }
    fn gained(&self) -> u32 {
        match (&self.old, &self.new) {
            (Some(old), Some(new)) if old.same(new) => new.count().saturating_sub(old.count()),
            (_, Some(new)) => new.count(),
            (_, None) => 0,
        }
    }
    /// Whether what this slot lost is what `to` gained.
    fn feeds(&self, to: &Self) -> bool {
        matches!((&self.old, &to.new), (Some(old), Some(new)) if old.same(new))
    }
}

/// `count` items that went from one changed slot to another (indexes into the changes).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Move {
    pub from: usize,
    pub to: usize,
    pub count: u32,
}

/// Pairs what slots gained with what others lost in the same frame. A gain with no matching loss
/// (put down from the cursor, sent by the server) has no move; one with a loss moves whole, since
/// a crafting result slot gives more than it showed.
pub fn match_moves<S: Stack>(changes: &[Change<S>]) -> Vec<Move> {
    let mut sources: Vec<(usize, u32)> = Vec::new();
    let mut targets: Vec<(usize, u32)> = Vec::new();
    for (i, change) in changes.iter().enumerate() {
        if change.lost() > 0 {
            sources.push((i, change.lost()));
        }
        if change.gained() > 0 {
            targets.push((i, change.gained()));
        }
    }
    let mut moves = Vec::new();
    // Whole stacks first, so that a sort or a swap pairs each stack with itself.
    for (to, need) in &mut targets {
        let whole = sources
            .iter_mut()
            .find(|(from, left)| *left == *need && changes[*from].feeds(&changes[*to]));
        if let Some((from, left)) = whole {
            moves.push(Move { from: *from, to: *to, count: *need });
            *left = 0;
            *need = 0;
        }
    }
    for (to, mut need) in targets {
        let first = moves.len();
        for (from, left) in &mut sources {
            let count = need.min(*left);
            if count > 0 && changes[*from].feeds(&changes[to]) {
                moves.push(Move { from: *from, to, count });
                *left -= count;
                need -= count;
            }
        }
        if need == 0 {
            continue;
        }
        if moves.len() > first {
            if let Some(last) = moves.last_mut() {
                last.count += need;
            }
        } else if let Some((from, _)) =
            sources.iter().find(|(from, _)| changes[*from].feeds(&changes[to]))
        {
            moves.push(Move { from: *from, to, count: need });
        }
    }
    moves
}

struct Seen<S> {
    slot: usize,
    stack: Option<S>,
    at: [f32; 2],
    pass: u64,
}

struct Flight<S> {
    from: usize,
    /// Where it started from, seen from its old slot: not 0 when it was still sliding there.
    offset: [f32; 2],
    to: usize,
    /// The moving items; the slot shows the rest of its stack until they land.
    stack: S,
    start: f64,
}

/// One open menu's slides. Each frame `visit` is told every slot as it is drawn, then `finish`
/// draws the slots `visit` held back. Positions are always this frame's, so a slide follows its
/// slots when the window changes size or the panel moves.
pub struct Slides<S> {
    seen: Vec<Seen<S>>,
    /// Where the next slot is expected in `seen`: menus draw their slots in the same order.
    next: usize,
    visited: usize,
    pass: u64,
    changes: Vec<Change<S>>,
    held: Vec<usize>,
    flights: Vec<Flight<S>>,
}

impl<S> Default for Slides<S> {
    fn default() -> Self {
        Self {
            seen: Vec::new(),
            next: 0,
            visited: 0,
            pass: 0,
            changes: Vec::new(),
            held: Vec::new(),
            flights: Vec::new(),
        }
    }
}

impl<S: Stack> Slides<S> {
    pub fn is_empty(&self) -> bool {
        self.seen.is_empty()
    }
    /// No slot was drawn yet this frame.
    pub fn starting(&self) -> bool {
        self.visited == 0
    }
    pub fn clear(&mut self) {
        *self = Self::default();
    }

    /// Slot `slot` is about to be drawn at `at`. True when `finish` draws it instead. A slot seen
    /// for the first time never slides. `covered`: the slot shows something other than its
    /// content (a drag's preview), so it is left alone.
    pub fn visit(&mut self, slot: usize, stack: Option<&S>, at: [f32; 2], covered: bool) -> bool {
        let expected = self.next.min(self.seen.len());
        let index = if self.seen.get(expected).is_some_and(|s| s.slot == slot) {
            expected
        } else if let Some(i) = self.seen.iter().position(|s| s.slot == slot) {
            i
        } else {
            let seen = Seen { slot, stack: stack.cloned(), at, pass: self.pass };
            self.seen.insert(expected, seen);
            self.next = expected + 1;
            self.visited += 1;
            return false;
        };
        self.next = index + 1;
        let seen = &mut self.seen[index];
        seen.at = at;
        if seen.pass != self.pass {
            seen.pass = self.pass;
            self.visited += 1;
        }
        let changed = match (&seen.stack, stack) {
            (None, None) => false,
            (Some(old), Some(new)) => old.count() != new.count() || !old.same(new),
            _ => true,
        };
        if changed {
            let old = std::mem::replace(&mut seen.stack, stack.cloned());
            if !covered {
                self.changes.push(Change { slot, old, new: stack.cloned() });
            }
        }
        if covered {
            self.flights.retain(|f| f.to != slot);
            return false;
        }
        let held = changed || self.flights.iter().any(|f| f.to == slot);
        if held {
            self.held.push(slot);
        }
        held
    }

    /// Every slot was drawn: starts this frame's slides, then draws the held slots and the moving
    /// icons over them. `now` is in milliseconds.
    pub fn finish(&mut self, now: f64, mut draw: impl FnMut(&S, [f32; 2])) {
        if self.visited != self.seen.len() {
            let pass = self.pass;
            self.seen.retain(|s| s.pass == pass);
            let seen = &self.seen;
            let shown = |slot: usize| seen.iter().any(|s| s.slot == slot);
            self.flights.retain(|f| shown(f.from) && shown(f.to));
        }
        self.flights.retain(|f| now - f.start < SLIDE_MS);
        if !self.changes.is_empty() {
            self.start_flights(now);
        }
        for &slot in &self.held {
            let Some(seen) = self.seen.iter().find(|s| s.slot == slot) else {
                continue;
            };
            let Some(stack) = &seen.stack else {
                continue;
            };
            let moving: u32 =
                self.flights.iter().filter(|f| f.to == slot).map(|f| f.stack.count()).sum();
            let resting = stack.count().saturating_sub(moving);
            if moving == 0 {
                draw(stack, seen.at);
            } else if resting > 0 {
                draw(&stack.with_count(resting), seen.at);
            }
        }
        for flight in &self.flights {
            if let Some(at) = self.flight_at(flight, now) {
                draw(&flight.stack, at);
            }
        }
        self.held.clear();
        self.changes.clear();
        self.next = 0;
        self.visited = 0;
        self.pass += 1;
    }

    fn slot_at(&self, slot: usize) -> Option<[f32; 2]> {
        self.seen.iter().find(|s| s.slot == slot).map(|s| s.at)
    }

    fn flight_at(&self, flight: &Flight<S>, now: f64) -> Option<[f32; 2]> {
        let (from, to) = (self.slot_at(flight.from)?, self.slot_at(flight.to)?);
        let t = ease_out((now - flight.start) / SLIDE_MS) as f32;
        Some(std::array::from_fn(|i| {
            let start = from[i] + flight.offset[i];
            start + (to[i] - start) * t
        }))
    }

    fn start_flights(&mut self, now: f64) {
        let changes = std::mem::take(&mut self.changes);
        // Items that left again before they landed: their slide ends, and the next one starts
        // from where their icon was.
        let mut left_from: Vec<(usize, [f32; 2])> = Vec::new();
        for change in &changes {
            let mut room = change.new.as_ref().map_or(0, S::count);
            for i in (0..self.flights.len()).rev() {
                let flight = &self.flights[i];
                if flight.to != change.slot {
                    continue;
                }
                let kept = change.new.as_ref().is_some_and(|new| new.same(&flight.stack))
                    && flight.stack.count() <= room;
                if kept {
                    room -= flight.stack.count();
                } else {
                    if let Some(at) = self.flight_at(flight, now) {
                        left_from.push((change.slot, at));
                    }
                    self.flights.remove(i);
                }
            }
        }
        for m in match_moves(&changes) {
            let (from, to) = (&changes[m.from], &changes[m.to]);
            let Some(stack) = &to.new else {
                continue;
            };
            let icon = left_from.iter().find(|(slot, _)| *slot == from.slot).map(|(_, at)| *at);
            let offset = match (icon, self.slot_at(from.slot)) {
                (Some(icon), Some(slot)) => [icon[0] - slot[0], icon[1] - slot[1]],
                _ => [0.0; 2],
            };
            self.flights.push(Flight {
                from: from.slot,
                offset,
                to: to.slot,
                stack: stack.with_count(m.count),
                start: now,
            });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    type Item = (char, u32);

    impl Stack for Item {
        fn count(&self) -> u32 {
            self.1
        }
        fn same(&self, other: &Self) -> bool {
            self.0 == other.0
        }
        fn with_count(&self, count: u32) -> Self {
            (self.0, count)
        }
    }

    fn change(slot: usize, old: Option<Item>, new: Option<Item>) -> Change<Item> {
        Change { slot, old, new }
    }

    /// One frame of a menu whose slots sit 18 apart: what `visit` let through and what `finish`
    /// drew.
    fn frame(
        slides: &mut Slides<Item>,
        slots: &[Option<Item>],
        now: f64,
    ) -> Vec<(Item, [f32; 2])> {
        frame_at(slides, slots, now, [0.0, 0.0])
    }

    fn frame_at(
        slides: &mut Slides<Item>,
        slots: &[Option<Item>],
        now: f64,
        origin: [f32; 2],
    ) -> Vec<(Item, [f32; 2])> {
        let mut drawn = Vec::new();
        for (slot, stack) in slots.iter().enumerate() {
            let at = [origin[0] + slot as f32 * 18.0, origin[1]];
            if !slides.visit(slot, stack.as_ref(), at, false) {
                drawn.extend(stack.map(|s| (s, at)));
            }
        }
        slides.finish(now, |stack, at| drawn.push((*stack, at)));
        drawn
    }

    fn total(drawn: &[(Item, [f32; 2])], item: char) -> u32 {
        drawn.iter().filter(|(s, _)| s.0 == item).map(|(s, _)| s.1).sum()
    }

    #[test]
    fn easing_starts_and_ends_on_the_slots_and_slows_down() {
        assert_eq!(ease_out(0.0), 0.0);
        assert_eq!(ease_out(1.0), 1.0);
        assert_eq!(ease_out(7.0), 1.0);
        assert!(ease_out(0.5) > 0.5);
        assert!(ease_out(0.2) - ease_out(0.1) > ease_out(0.9) - ease_out(0.8));
    }

    #[test]
    fn a_swap_pairs_each_stack_with_itself() {
        let changes =
            [change(3, Some(('a', 5)), Some(('b', 5))), change(9, Some(('b', 5)), Some(('a', 5)))];
        assert_eq!(
            match_moves(&changes),
            [Move { from: 1, to: 0, count: 5 }, Move { from: 0, to: 1, count: 5 }]
        );
    }

    #[test]
    fn a_stack_split_over_two_slots_moves_as_two() {
        let changes = [
            change(0, Some(('a', 64)), None),
            change(1, Some(('a', 50)), Some(('a', 64))),
            change(2, None, Some(('a', 50))),
        ];
        assert_eq!(
            match_moves(&changes),
            [Move { from: 0, to: 1, count: 14 }, Move { from: 0, to: 2, count: 50 }]
        );
    }

    #[test]
    fn merged_stacks_come_from_every_slot_they_left() {
        let changes = [
            change(0, Some(('a', 10)), Some(('a', 30))),
            change(1, Some(('a', 12)), None),
            change(2, Some(('a', 8)), None),
        ];
        assert_eq!(
            match_moves(&changes),
            [Move { from: 1, to: 0, count: 12 }, Move { from: 2, to: 0, count: 8 }]
        );
    }

    #[test]
    fn a_crafting_result_feeds_more_than_it_showed() {
        let changes = [
            change(200, Some(('p', 4)), None),
            change(1, None, Some(('p', 64))),
            change(2, None, Some(('p', 64))),
        ];
        assert_eq!(
            match_moves(&changes),
            [Move { from: 0, to: 1, count: 64 }, Move { from: 0, to: 2, count: 64 }]
        );
    }

    #[test]
    fn items_from_the_cursor_or_the_server_do_not_move() {
        assert!(match_moves(&[change(0, None, Some(('a', 3)))]).is_empty());
        assert!(match_moves(&[change(0, Some(('a', 3)), None)]).is_empty());
        let other = [change(0, Some(('a', 3)), None), change(1, None, Some(('b', 3)))];
        assert!(match_moves(&other).is_empty());
    }

    #[test]
    fn nothing_slides_on_the_first_frame_of_a_menu() {
        let mut slides = Slides::default();
        let drawn = frame(&mut slides, &[Some(('a', 1)), None], 0.0);
        assert_eq!(drawn, [(('a', 1), [0.0, 0.0])]);
        slides.clear();
        let drawn = frame(&mut slides, &[None, Some(('a', 1))], 16.0);
        assert_eq!(drawn, [(('a', 1), [18.0, 0.0])]);
    }

    #[test]
    fn a_moved_stack_slides_from_its_old_slot_and_lands() {
        let mut slides = Slides::default();
        frame(&mut slides, &[Some(('a', 8)), None], 0.0);
        let after = [None, Some(('a', 8))];
        assert_eq!(frame(&mut slides, &after, 100.0), [(('a', 8), [0.0, 0.0])]);
        let half = frame(&mut slides, &after, 100.0 + SLIDE_MS / 2.0);
        assert_eq!(half.len(), 1);
        assert!(half[0].1[0] > 9.0 && half[0].1[0] < 18.0);
        assert_eq!(frame(&mut slides, &after, 100.0 + SLIDE_MS), [(('a', 8), [18.0, 0.0])]);
        assert!(!slides.visit(0, None, [0.0, 0.0], false));
        assert!(!slides.visit(1, Some(&('a', 8)), [18.0, 0.0], false));
    }

    #[test]
    fn no_item_is_drawn_twice_or_lost_while_stacks_merge() {
        let mut slides = Slides::default();
        frame(&mut slides, &[Some(('a', 30)), Some(('a', 50)), None], 0.0);
        let after = [None, Some(('a', 64)), Some(('a', 16))];
        for now in [10.0, 40.0, 90.0, 129.0, 131.0, 500.0] {
            assert_eq!(total(&frame(&mut slides, &after, now), 'a'), 80, "at {now}");
        }
    }

    #[test]
    fn a_stack_sent_back_mid_slide_turns_round_where_it_is() {
        let mut slides = Slides::default();
        let before = [Some(('a', 8)), None];
        frame(&mut slides, &before, 0.0);
        frame(&mut slides, &[None, Some(('a', 8))], 10.0);
        let there = frame(&mut slides, &[None, Some(('a', 8))], 60.0)[0].1[0];
        let back = frame(&mut slides, &before, 60.0);
        assert_eq!(back.len(), 1);
        assert!((back[0].1[0] - there).abs() < 1e-3);
        assert_eq!(frame(&mut slides, &before, 60.0 + SLIDE_MS), [(('a', 8), [0.0, 0.0])]);
    }

    #[test]
    fn a_slide_follows_its_slots_when_the_panel_moves() {
        let mut slides = Slides::default();
        frame(&mut slides, &[Some(('a', 8)), None], 0.0);
        let after = [None, Some(('a', 8))];
        frame(&mut slides, &after, 10.0);
        let still = frame(&mut slides, &after, 50.0)[0].1;
        let moved = frame_at(&mut slides, &after, 50.0, [100.0, 40.0])[0].1;
        assert!((moved[0] - still[0] - 100.0).abs() < 1e-3);
        assert!((moved[1] - 40.0).abs() < 1e-3);
    }

    #[test]
    fn a_slot_that_goes_away_ends_its_slides() {
        let mut slides = Slides::default();
        frame(&mut slides, &[None, Some(('a', 8))], 0.0);
        frame(&mut slides, &[Some(('a', 8)), None], 10.0);
        assert_eq!(frame(&mut slides, &[Some(('a', 8))], 20.0), [(('a', 8), [0.0, 0.0])]);
    }

    #[test]
    fn a_stack_replaced_mid_slide_stops_it() {
        let mut slides = Slides::default();
        frame(&mut slides, &[Some(('a', 8)), None], 0.0);
        frame(&mut slides, &[None, Some(('a', 8))], 10.0);
        let drawn = frame(&mut slides, &[None, Some(('b', 2))], 20.0);
        assert_eq!(drawn, [(('b', 2), [18.0, 0.0])]);
    }

    #[test]
    fn a_dragged_slot_is_left_to_the_game() {
        let mut slides = Slides::default();
        frame(&mut slides, &[Some(('a', 8)), None], 0.0);
        assert!(slides.visit(0, None, [0.0, 0.0], false));
        assert!(!slides.visit(1, Some(&('a', 8)), [18.0, 0.0], true));
        let mut drawn = 0;
        slides.finish(10.0, |_, _| drawn += 1);
        assert_eq!(drawn, 0);
    }
}
