package m1demo;
import net.fabricmc.api.ClientModInitializer;
import net.fabricmc.fabric.api.client.item.v1.ItemTooltipCallback;
import net.minecraft.network.chat.Component;
/** Adds "Durability: left / max" to the tooltip of any item that can wear out. */
public class DurabilityNumbers implements ClientModInitializer {
    @Override public void onInitializeClient() {
        ItemTooltipCallback.EVENT.register((stack, context, flag, lines) -> {
            if (stack.isDamageableItem()) {
                int max = stack.getMaxDamage();
                lines.add(Component.literal("Durability: " + (max - stack.getDamageValue()) + " / " + max));
            }
        });
    }
}
