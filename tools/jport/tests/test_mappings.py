import glob
import io
import os
import sys
import tempfile
import unittest
import zipfile
from pathlib import Path

sys.path.insert(0, os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
import jport_mappings as jm  # noqa: E402

TINY = """v1\tofficial\tintermediary
CLASS\ta\tnet/minecraft/class_1
CLASS\tb\tnet/minecraft/class_2
METHOD\ta\t()V\ta\tmethod_10
METHOD\tb\t()I\ta\tmethod_20
METHOD\tb\t(La;)V\tb\tmethod_21
FIELD\tb\tLa;\ta\tfield_30
"""
# obfuscated names repeat across classes: a.a and b.a are different methods
PROGUARD = """# comment
net.minecraft.world.Foo -> a:
    1:1:void tick() -> a
net.minecraft.world.Bar -> b:
    int count() -> a
    void adopt(net.minecraft.world.Foo) -> b
    net.minecraft.world.Foo parent -> a
"""


class ExactMappings(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.tmp = tempfile.mkdtemp()
        root = Path(cls.tmp)
        d = root / "libraries/net/fabricmc/intermediary/9.9"
        d.mkdir(parents=True)
        with zipfile.ZipFile(d / "intermediary-9.9.jar", "w") as z:
            z.writestr("mappings/mappings.tiny", TINY)
        v = root / "versions/9.9"
        v.mkdir(parents=True)
        (v / "client.txt").write_text(PROGUARD)
        cls.old_cache = jm.CACHE
        jm.CACHE = root / "cache"
        cls.t = jm.load("9.9", [str(root)])

    @classmethod
    def tearDownClass(cls):
        jm.CACHE = cls.old_cache

    def test_join_on_owner_and_descriptor(self):
        t = self.t
        self.assertEqual(jm.remap_member(t, "method", "net/minecraft/class_1", "method_10", "()V"),
                         ("net/minecraft/world/Foo", "tick", "()V"))
        self.assertEqual(jm.remap_member(t, "method", "net/minecraft/class_2", "method_20", "()I"),
                         ("net/minecraft/world/Bar", "count", "()I"))
        self.assertEqual(jm.remap_member(t, "method", "net/minecraft/class_2", "method_21", "(Lnet/minecraft/class_1;)V"),
                         ("net/minecraft/world/Bar", "adopt", "(Lnet/minecraft/world/Foo;)V"))

    def test_field(self):
        self.assertEqual(jm.remap_member(self.t, "field", "net/minecraft/class_2", "field_30", "Lnet/minecraft/class_1;"),
                         ("net/minecraft/world/Bar", "parent", "Lnet/minecraft/world/Foo;"))

    def test_inherited_member_falls_back_to_name_and_desc(self):
        self.assertEqual(jm.remap_member(self.t, "method", "net/minecraft/class_2", "method_10", "()V")[1], "tick")

    def test_unknown_passes_through(self):
        self.assertEqual(jm.remap_member(self.t, "method", "java/lang/String", "length", "()I"),
                         ("java/lang/String", "length", "()I"))
        self.assertEqual(jm.remap_member(self.t, "method", "com/x/Mod", "run", "(Lnet/minecraft/class_1;[Lnet/minecraft/class_2;)V"),
                         ("com/x/Mod", "run", "(Lnet/minecraft/world/Foo;[Lnet/minecraft/world/Bar;)V"))

    def test_legacy_callers(self):
        self.assertEqual(jm.remap_name("net.minecraft.class_1#method_10", self.t), "net.minecraft.world.Foo#tick")

    def test_cache_version_in_filename(self):
        self.assertTrue(list(jm.CACHE.glob("intermediary-mojang-v2-9.9.json")))


class RealMappings(unittest.TestCase):
    # Found in a Minecraft folder's instances (JPORT_MC_ROOTS names others, e.g. a launcher's).
    JAR = next((j for root in jm.ROOTS for j in glob.glob(f"{root}/instances/*/mods/durabilitytooltip-1.1.6-fabric-mc1.21.11.jar")), None)

    def test_durability_tooltip_refs(self):
        t = jm.load("1.21.11")
        if not (t and self.JAR):
            self.skipTest("mappings or durability tooltip jar absent")
        import jport_bytecode as bc
        classes = bc.load_jar(self.JAR)
        self.assertEqual(len(classes), 5)
        own = {c.name for c in classes}
        got = set()
        for c in classes:
            for kind, o, n, d in c.member_refs():
                if o in own:
                    continue
                k = "field" if kind in ("getstatic", "putstatic", "getfield", "putfield") else "method"
                ro, rn, rd = jm.remap_member(t, k, o, n, d)
                got.add(f"{ro.rsplit('/', 1)[-1]}.{rn}{rd}" if k == "method" else f"{ro.rsplit('/', 1)[-1]}.{rn}")
        mc = "Lnet/minecraft/network/chat/MutableComponent;"
        for want in ("ItemStack.getDamageValue()I", "ItemStack.getMaxDamage()I", "ItemStack.isDamageableItem()Z",
                     "ItemStack.isDamaged()Z", f"Component.translatable(Ljava/lang/String;){mc}",
                     f"MutableComponent.withStyle(Lnet/minecraft/ChatFormatting;){mc}", "ChatFormatting.GRAY",
                     "BuiltInRegistries.ITEM", "TooltipFlag.isAdvanced()Z"):
            self.assertIn(want, got)


if __name__ == "__main__":
    unittest.main()
