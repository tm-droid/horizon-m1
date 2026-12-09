//! `jrt`: the Java runtime for jport-converted mods. std only, no dependencies.
//!
//! The crate root is `mod.rs` so the same tree works as a standalone crate (`[lib] path = "src/mod.rs"`) and
//! when copied into a generated package as `src/jrt/` and mounted with `mod jrt;`. Every module is a direct
//! child of this one and reaches its siblings through `super::`, never `crate::`.
//!
//! # Object model
//! `Ref = Option<Arc<dyn Object>>` (null = `None`); everything is `Send + Sync`. `Class` values are statics
//! compared by address. `Value` boxes arguments for `Object::call` (library -> mod callbacks, keyed by
//! `"owner.name(desc)"`). Besides the fixed `Object` methods the trait has one defaulted extra,
//! `enum_base()`, which generated enums override (see `enums`).
//!
//! # Calling convention (what `coverage.json` points at)
//! * Every library function returns `Result<T, Throw>`; `?` propagates a Java exception.
//! * Virtual/interface members: `fn name(this: &Ref, args...)`, args in Java-typed Rust (`i32`, `i64`, `f32`,
//!   `f64`, `bool`, `i8`, `u16`, `i16`, `Ref`). `this` is checked: null gives NullPointerException.
//! * Static members: `fn name(args...)`.
//! * Constructors fold NEW + `<init>`: `fn new_xxx(args...) -> Result<Ref, Throw>`.
//! * Fields: `pub const` (read it directly) or a zero-argument `pub fn` getter (`"call": true` in the JSON).
//! * `string::concat(recipe, args)` returns `Result<Ref, Throw>`: both `\u{1}` and `\u{2}` consume the next
//!   entry of `args` (the translator may also inline constants into the recipe).
//! * Bytecode helpers that are not Java members (`math::idiv`, `array::get`, `object::instance_of`...) are
//!   not in the coverage table.
//!
//! `coverage.json` is generated from `/// @java <kind> <owner.name(desc)>...` doc tags on the functions
//! (`gen_coverage.py`); `test_coverage.py` checks it is current and that each path exists.
#![allow(clippy::new_ret_no_self, clippy::type_complexity, clippy::should_implement_trait)]

#[macro_use]
pub mod object;
pub mod array;
pub mod boxed;
pub mod collection;
pub mod enums;
pub mod exceptions;
pub mod func;
pub mod list;
pub mod map;
pub mod math;
pub mod objects;
pub mod optional;
pub mod regex;
pub mod sb;
pub mod stream;
pub mod string;
pub mod system;

pub use exceptions::*;
pub use object::*;
pub use string::{jstr, lit, JString};
