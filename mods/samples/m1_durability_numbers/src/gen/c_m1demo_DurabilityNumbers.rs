#![allow(unused_mut, unused_variables, unreachable_code, unused_assignments, non_snake_case, dead_code, unused_imports)]
use crate::jrt;
use crate::r#gen::dispatch;
use crate::compat;

pub static CLASS: jrt::Class = jrt::Class { name: "m1demo/DurabilityNumbers", super_class: Some(&jrt::object::OBJECT), interfaces: &[&compat::fabric::initializers::CLIENT_MOD_INITIALIZER] };
pub static INIT: jrt::ClassInit = jrt::ClassInit::new("m1demo/DurabilityNumbers");
pub fn clinit() -> Result<(), jrt::Throw> { INIT.ensure(|| { Ok(()) }) }
pub struct T {
    pub me: jrt::Field<Option<std::sync::Weak<dyn jrt::Object>>>,
}
pub fn alloc() -> T { T { me: jrt::Field::new(None),  } }
pub fn as_this(r: &jrt::Ref) -> Result<&T, jrt::Throw> {
    let a = r.as_ref().ok_or_else(jrt::npe)?;
    let an = a.as_any();
    if let Some(x) = an.downcast_ref::<T>() { return Ok(x); }
    Err(jrt::class_cast(&format!("class {} cannot be cast to class m1demo.DurabilityNumbers", a.class().java_name())))
}
pub fn m__init__62febe(p0: jrt::Ref) -> Result<(), jrt::Throw> {
    let mut l0_r: jrt::Ref = None;
    let mut s0_r: jrt::Ref = None;
    l0_r = p0;
    let mut pc: usize = 0;
    loop { match pc {
        0 => {
            s0_r = l0_r.clone();
            return Ok(());
        }
        _ => unreachable!("pc"),
    } }
}

pub fn m_onInitializeClient_62febe(p0: jrt::Ref) -> Result<(), jrt::Throw> {
    let mut s0_r: jrt::Ref = None;
    let mut s1_r: jrt::Ref = None;
    let mut l0_r: jrt::Ref = None;
    l0_r = p0;
    let mut pc: usize = 0;
    loop { match pc {
        0 => {
            s0_r = compat::fabric::item_tooltip::event();
            s1_r = jrt::rf(crate::r#gen::lambdas::L0 { caps: vec![] });
            compat::fabric::event::register(&s0_r, &s1_r)?;
            return Ok(());
        }
        _ => unreachable!("pc"),
    } }
}

pub fn m_lambda_onInitializeClient_0_a3c84a(p0: jrt::Ref, p1: jrt::Ref, p2: jrt::Ref, p3: jrt::Ref) -> Result<(), jrt::Throw> {
    let mut l0_r: jrt::Ref = None;
    let mut l3_r: jrt::Ref = None;
    let mut l4_i: i32 = 0;
    let mut s0_i: i32 = 0;
    let mut s0_r: jrt::Ref = None;
    let mut s1_i: i32 = 0;
    let mut s1_r: jrt::Ref = None;
    let mut s2_i: i32 = 0;
    let mut s2_r: jrt::Ref = None;
    l0_r = p0;
    let mut l1_r: jrt::Ref = None;
    l1_r = p1;
    let mut l2_r: jrt::Ref = None;
    l2_r = p2;
    l3_r = p3;
    let mut pc: usize = 0;
    loop { match pc {
        0 => {
            s0_r = l0_r.clone();
            s0_i = (compat::minecraft::item_stack::is_damageable_item(&s0_r)?) as i32;
            pc = if s0_i == 0 { 37 } else { 7 }; continue;
        }
        7 => {
            s0_r = l0_r.clone();
            s0_i = compat::minecraft::item_stack::get_max_damage(&s0_r)?;
            l4_i = s0_i;
            s0_r = l3_r.clone();
            s1_i = l4_i;
            s2_r = l0_r.clone();
            s2_i = compat::minecraft::item_stack::get_damage_value(&s2_r)?;
            s1_i = s1_i.wrapping_sub(s2_i);
            s2_i = l4_i;
            s1_r = jrt::string::concat("Durability: \u{1} / \u{1}", &[jrt::Value::I(s1_i), jrt::Value::I(s2_i)])?;
            s1_r = compat::minecraft::component::literal(&s1_r)?;
            s0_i = (jrt::collection::add(&s0_r, &s1_r)?) as i32;
            pc = 37; continue;
        }
        37 => {
            return Ok(());
        }
        _ => unreachable!("pc"),
    } }
}

pub fn new_62febe() -> Result<jrt::Ref, jrt::Throw> {
    clinit()?;
    let a = std::sync::Arc::new(alloc());
    let d: std::sync::Arc<dyn jrt::Object> = a.clone();
    a.me.set(Some(std::sync::Arc::downgrade(&d)));
    let r: jrt::Ref = Some(d);
    m__init__62febe(r.clone())?;
    Ok(r)
}
impl jrt::Object for T {
    fn class(&self) -> &'static jrt::Class { &CLASS }
    fn as_any(&self) -> &dyn std::any::Any { self }
}
