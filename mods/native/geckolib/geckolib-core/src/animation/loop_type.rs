//! Loop handling for animations, matching GeckoLib 26.3's `LoopType`.

/// Post-play loop behaviour for an animation stage.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum LoopType {
    /// Defer to the loop type defined in the `.animation.json` file.
    #[default]
    Default,
    /// Play once and stop (or advance to the next stage).
    PlayOnce,
    /// Play once and hold on the final frame until externally stopped.
    HoldOnLastFrame,
    /// Repeat continuously until externally stopped.
    Loop,
}

impl LoopType {
    /// Parse a loop type string from Bedrock/GeckoLib animation JSON or wire names.
    pub fn from_name(name: &str) -> Self {
        match name.to_ascii_lowercase().as_str() {
            "default" => Self::Default,
            "hold_on_last_frame" => Self::HoldOnLastFrame,
            "loop" | "true" => Self::Loop,
            _ => Self::PlayOnce,
        }
    }

    /// `LoopType.fromString` as the network codec uses it: an exact, case-sensitive lookup in
    /// GeckoLib's registry (`default`, `play_once`, `false`, `hold_on_last_frame`, `loop`,
    /// `true`), anything else `PLAY_ONCE`.
    pub fn from_wire(name: &str) -> Self {
        match name {
            "default" => Self::Default,
            "hold_on_last_frame" => Self::HoldOnLastFrame,
            "loop" | "true" => Self::Loop,
            _ => Self::PlayOnce,
        }
    }

    /// `LoopType.getId()` as Java GeckoLib 26.3 returns it, which is what its server writes on
    /// the wire. `getId` returns the first registered name for the instance in the iteration
    /// order of its `ConcurrentHashMap` (16 bins once the six built-in names are in), so
    /// `PLAY_ONCE` goes out as `"false"` (bin 8, before `"play_once"` in bin 9) and `LOOP` as
    /// `"loop"` (bin 6, before `"true"` in bin 8).
    pub const fn wire_id(self) -> &'static str {
        match self {
            Self::Default => "default",
            Self::PlayOnce => "false",
            Self::HoldOnLastFrame => "hold_on_last_frame",
            Self::Loop => "loop",
        }
    }

    /// Canonical string identifier matching GeckoLib's `LoopType.getId()`.
    pub const fn id(self) -> &'static str {
        match self {
            Self::Default => "default",
            Self::PlayOnce => "play_once",
            Self::HoldOnLastFrame => "hold_on_last_frame",
            Self::Loop => "loop",
        }
    }
}
