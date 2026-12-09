//! `net.minecraft.network.chat.Component`: a literal or translatable text with children and an optional
//! top-level ChatFormatting colour; or a line the tooltip already had (`Content::Existing`).
use crate::compat::minecraft::chat_formatting;
use crate::jrt::string::{display, jstr};
use crate::jrt::*;
use mod_api::Text;
use std::any::Any;
use std::sync::Mutex;

/// @javaclass net/minecraft/network/chat/Component - - interface
pub static COMPONENT: Class = Class { name: "net/minecraft/network/chat/Component", super_class: None, interfaces: &[] };
/// @javaclass net/minecraft/network/chat/MutableComponent java/lang/Object net/minecraft/network/chat/Component class
pub static MUTABLE_COMPONENT: Class = Class { name: "net/minecraft/network/chat/MutableComponent", super_class: Some(&OBJECT), interfaces: &[&COMPONENT] };

#[derive(Clone)]
pub enum Content {
    Literal(String),
    Translatable(String, Vec<Ref>),
    /// A line the tooltip had before the hook ran, with its colour.
    Existing(Text, u32),
}

pub struct Comp {
    pub content: Content,
    pub color: Mutex<Option<u32>>,
    pub children: Mutex<Vec<Ref>>,
}
impl Comp {
    pub fn new(content: Content) -> Ref {
        rf(Comp { content, color: Mutex::new(None), children: Mutex::new(Vec::new()) })
    }
    pub fn is_existing(&self) -> bool {
        matches!(self.content, Content::Existing(..))
    }
}
impl Object for Comp {
    fn class(&self) -> &'static Class {
        &MUTABLE_COMPONENT
    }
    fn as_any(&self) -> &dyn Any {
        self
    }
}

/// The SDK `Text` for a component argument or child: a `Comp`, or any other object as its string.
pub fn to_text(r: &Ref) -> Result<Text, Throw> {
    let Some(c) = downcast::<Comp>(r) else { return Ok(Text::literal(display(r)?)) };
    let mut t = match &c.content {
        Content::Literal(s) => Text::literal(s.clone()),
        Content::Translatable(k, args) => Text::translate(k.clone(), args.iter().map(to_text).collect::<Result<_, _>>()?),
        Content::Existing(t, _) => t.clone(),
    };
    for child in lk(&c.children).iter() {
        t.children.push(to_text(child)?);
    }
    Ok(t)
}
/// The line colour: the top-level ChatFormatting colour (red in the low byte), else `u32::MAX`.
pub fn line_color(c: &Comp) -> u32 {
    match (&c.content, *lk(&c.color)) {
        (_, Some(rgb)) => u32::from_le_bytes([(rgb >> 16) as u8, (rgb >> 8) as u8, rgb as u8, 255]),
        (Content::Existing(_, col), None) => *col,
        _ => u32::MAX,
    }
}

/// @java static net/minecraft/network/chat/Component.literal(Ljava/lang/String;)Lnet/minecraft/network/chat/MutableComponent;
pub fn literal(s: &Ref) -> Result<Ref, Throw> {
    Ok(Comp::new(Content::Literal(display(s)?)))
}
/// @java static net/minecraft/network/chat/Component.translatable(Ljava/lang/String;)Lnet/minecraft/network/chat/MutableComponent;
pub fn translatable(key: &Ref) -> Result<Ref, Throw> {
    Ok(Comp::new(Content::Translatable(display(key)?, Vec::new())))
}
/// @java static net/minecraft/network/chat/Component.translatable(Ljava/lang/String;[Ljava/lang/Object;)Lnet/minecraft/network/chat/MutableComponent;
pub fn translatable_args(key: &Ref, args: &Ref) -> Result<Ref, Throw> {
    Ok(Comp::new(Content::Translatable(display(key)?, crate::jrt::array::to_vec::<Ref>(args)?)))
}
/// @java virtual net/minecraft/network/chat/Component.getString()Ljava/lang/String;
pub fn get_string(this: &Ref) -> Result<Ref, Throw> {
    let c = req::<Comp>(this)?;
    Ok(jstr(&match &c.content {
        Content::Literal(s) | Content::Translatable(s, _) => s.clone(),
        Content::Existing(..) => String::new(),
    }))
}
/// @java virtual net/minecraft/network/chat/MutableComponent.withStyle(Lnet/minecraft/ChatFormatting;)Lnet/minecraft/network/chat/MutableComponent;
pub fn with_style(this: &Ref, f: &Ref) -> Result<Ref, Throw> {
    let i = chat_formatting::ordinal_of(f)?;
    *lk(&req::<Comp>(this)?.color) = chat_formatting::rgb(i);
    Ok(this.clone())
}
/// @java virtual net/minecraft/network/chat/MutableComponent.append(Lnet/minecraft/network/chat/Component;)Lnet/minecraft/network/chat/MutableComponent;
pub fn append(this: &Ref, other: &Ref) -> Result<Ref, Throw> {
    req::<Comp>(other)?;
    lk(&req::<Comp>(this)?.children).push(other.clone());
    Ok(this.clone())
}
