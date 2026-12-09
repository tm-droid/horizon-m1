package net.fabricmc.fabric.api.client.item.v1;
import net.fabricmc.fabric.api.event.Event; import net.minecraft.world.item.*; import net.minecraft.network.chat.Component; import java.util.List;
public interface ItemTooltipCallback { Event<ItemTooltipCallback> EVENT = null; void getTooltip(ItemStack stack, Item.TooltipContext context, TooltipFlag type, List<Component> lines); }
