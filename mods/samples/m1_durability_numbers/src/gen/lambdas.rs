#![allow(unused_variables, unused_mut, dead_code, unused_imports, non_snake_case, non_upper_case_globals)]
use super::dispatch;
use crate::jrt;
use crate::compat;

pub struct L0 { pub caps: Vec<jrt::Value> }
pub static L0_CLASS: jrt::Class = jrt::Class { name: "m1demo/DurabilityNumbers$$Lambda$0", super_class: Some(&jrt::object::OBJECT), interfaces: &[&compat::fabric::initializers::ITEM_TOOLTIP_CALLBACK] };
impl jrt::Object for L0 {
    fn class(&self) -> &'static jrt::Class { &L0_CLASS }
    fn as_any(&self) -> &dyn std::any::Any { self }
    fn call(&self, method: &str, args: Vec<jrt::Value>) -> Result<jrt::Value, jrt::Throw> {
        if method != "net/fabricmc/fabric/api/client/item/v1/ItemTooltipCallback.getTooltip(Lnet/minecraft/world/item/ItemStack;Lnet/minecraft/world/item/Item$TooltipContext;Lnet/minecraft/world/item/TooltipFlag;Ljava/util/List;)V" || args.len() != 4 { return Err(jrt::abstract_method(method)); }
        let all: Vec<jrt::Value> = self.caps.iter().cloned().chain(args).collect();
        let mut l0_r: jrt::Ref = jrt::boxed::adapt_ref(all[0].clone())?;
        let mut l1_r: jrt::Ref = jrt::boxed::adapt_ref(all[1].clone())?;
        let mut l2_r: jrt::Ref = jrt::boxed::adapt_ref(all[2].clone())?;
        let mut l3_r: jrt::Ref = jrt::boxed::adapt_ref(all[3].clone())?;
        crate::r#gen::c_m1demo_DurabilityNumbers::m_lambda_onInitializeClient_0_a3c84a(l0_r.clone(), l1_r.clone(), l2_r.clone(), l3_r.clone())?;
        Ok(jrt::Value::Void)
    }
}
