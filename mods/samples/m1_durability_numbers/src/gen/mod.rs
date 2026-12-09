#![allow(non_snake_case, non_upper_case_globals, non_camel_case_types, unused, unreachable_code, unreachable_patterns)]
pub mod dispatch;
pub mod arrays;
pub mod lambdas;
pub mod c_m1demo_DurabilityNumbers;

pub fn entrypoints() -> Result<(), crate::jrt::Throw> {
    let args = crate::jrt::array::new_ref(&crate::jrt::OBJECT, 0)?;
    let o = c_m1demo_DurabilityNumbers::new_62febe()?;
    c_m1demo_DurabilityNumbers::m_onInitializeClient_62febe(o.clone())?;
    Ok(())
}
