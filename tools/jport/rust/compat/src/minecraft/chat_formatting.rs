//! `net.minecraft.ChatFormatting`: the 22 vanilla constants with vanilla colours.
use crate::jrt::enums::{register_enum, EnumBase};
use crate::jrt::*;
use std::any::Any;
use std::sync::OnceLock;

/// @javaclass net/minecraft/ChatFormatting java/lang/Enum - class
pub static CHAT_FORMATTING: Class = Class { name: "net/minecraft/ChatFormatting", super_class: Some(&ENUM), interfaces: &[] };

pub const NAMES: [&str; 22] = ["BLACK", "DARK_BLUE", "DARK_GREEN", "DARK_AQUA", "DARK_RED", "DARK_PURPLE", "GOLD", "GRAY", "DARK_GRAY", "BLUE", "GREEN", "AQUA", "RED", "LIGHT_PURPLE", "YELLOW", "WHITE", "OBFUSCATED", "BOLD", "STRIKETHROUGH", "UNDERLINE", "ITALIC", "RESET"];
pub const RGB: [Option<u32>; 22] = [Some(0x000000), Some(0x0000AA), Some(0x00AA00), Some(0x00AAAA), Some(0xAA0000), Some(0xAA00AA), Some(0xFFAA00), Some(0xAAAAAA), Some(0x555555), Some(0x5555FF), Some(0x55FF55), Some(0x55FFFF), Some(0xFF5555), Some(0xFF55FF), Some(0xFFFF55), Some(0xFFFFFF), None, None, None, None, None, None];

pub struct Fmt(pub EnumBase);
impl Object for Fmt {
    fn class(&self) -> &'static Class {
        &CHAT_FORMATTING
    }
    fn as_any(&self) -> &dyn Any {
        self
    }
    fn enum_base(&self) -> Option<&EnumBase> {
        Some(&self.0)
    }
}

fn all() -> &'static Vec<Ref> {
    static A: OnceLock<Vec<Ref>> = OnceLock::new();
    A.get_or_init(|| {
        let v: Vec<Ref> = NAMES.iter().enumerate().map(|(i, n)| rf(Fmt(EnumBase::new(&CHAT_FORMATTING, n, i as i32)))).collect();
        register_enum(&CHAT_FORMATTING, v.clone());
        v
    })
}
pub fn get(i: usize) -> Ref {
    all()[i].clone()
}
pub fn rgb(i: usize) -> Option<u32> {
    RGB[i]
}
pub fn name(i: usize) -> &'static str {
    NAMES[i]
}
/// The constant's ordinal; throws NullPointerException / ClassCastException for anything else.
pub fn ordinal_of(r: &Ref) -> Result<usize, Throw> {
    Ok(req::<Fmt>(r)?.0.ordinal as usize)
}

/// @java field net/minecraft/ChatFormatting.BLACK:Lnet/minecraft/ChatFormatting;
pub fn black() -> Ref {
    get(0)
}

/// @java field net/minecraft/ChatFormatting.DARK_BLUE:Lnet/minecraft/ChatFormatting;
pub fn dark_blue() -> Ref {
    get(1)
}

/// @java field net/minecraft/ChatFormatting.DARK_GREEN:Lnet/minecraft/ChatFormatting;
pub fn dark_green() -> Ref {
    get(2)
}

/// @java field net/minecraft/ChatFormatting.DARK_AQUA:Lnet/minecraft/ChatFormatting;
pub fn dark_aqua() -> Ref {
    get(3)
}

/// @java field net/minecraft/ChatFormatting.DARK_RED:Lnet/minecraft/ChatFormatting;
pub fn dark_red() -> Ref {
    get(4)
}

/// @java field net/minecraft/ChatFormatting.DARK_PURPLE:Lnet/minecraft/ChatFormatting;
pub fn dark_purple() -> Ref {
    get(5)
}

/// @java field net/minecraft/ChatFormatting.GOLD:Lnet/minecraft/ChatFormatting;
pub fn gold() -> Ref {
    get(6)
}

/// @java field net/minecraft/ChatFormatting.GRAY:Lnet/minecraft/ChatFormatting;
pub fn gray() -> Ref {
    get(7)
}

/// @java field net/minecraft/ChatFormatting.DARK_GRAY:Lnet/minecraft/ChatFormatting;
pub fn dark_gray() -> Ref {
    get(8)
}

/// @java field net/minecraft/ChatFormatting.BLUE:Lnet/minecraft/ChatFormatting;
pub fn blue() -> Ref {
    get(9)
}

/// @java field net/minecraft/ChatFormatting.GREEN:Lnet/minecraft/ChatFormatting;
pub fn green() -> Ref {
    get(10)
}

/// @java field net/minecraft/ChatFormatting.AQUA:Lnet/minecraft/ChatFormatting;
pub fn aqua() -> Ref {
    get(11)
}

/// @java field net/minecraft/ChatFormatting.RED:Lnet/minecraft/ChatFormatting;
pub fn red() -> Ref {
    get(12)
}

/// @java field net/minecraft/ChatFormatting.LIGHT_PURPLE:Lnet/minecraft/ChatFormatting;
pub fn light_purple() -> Ref {
    get(13)
}

/// @java field net/minecraft/ChatFormatting.YELLOW:Lnet/minecraft/ChatFormatting;
pub fn yellow() -> Ref {
    get(14)
}

/// @java field net/minecraft/ChatFormatting.WHITE:Lnet/minecraft/ChatFormatting;
pub fn white() -> Ref {
    get(15)
}

/// @java field net/minecraft/ChatFormatting.OBFUSCATED:Lnet/minecraft/ChatFormatting;
pub fn obfuscated() -> Ref {
    get(16)
}

/// @java field net/minecraft/ChatFormatting.BOLD:Lnet/minecraft/ChatFormatting;
pub fn bold() -> Ref {
    get(17)
}

/// @java field net/minecraft/ChatFormatting.STRIKETHROUGH:Lnet/minecraft/ChatFormatting;
pub fn strikethrough() -> Ref {
    get(18)
}

/// @java field net/minecraft/ChatFormatting.UNDERLINE:Lnet/minecraft/ChatFormatting;
pub fn underline() -> Ref {
    get(19)
}

/// @java field net/minecraft/ChatFormatting.ITALIC:Lnet/minecraft/ChatFormatting;
pub fn italic() -> Ref {
    get(20)
}

/// @java field net/minecraft/ChatFormatting.RESET:Lnet/minecraft/ChatFormatting;
pub fn reset() -> Ref {
    get(21)
}
