"""Tests for jport_classfile / jport_analyze. Synthetic jars are built in-test."""
import glob
import io
import json
import os
import struct
import sys
import tempfile
import unittest
import zipfile

sys.path.insert(0, os.path.join(os.path.dirname(os.path.abspath(__file__)), ".."))

import jport_analyze as ja  # noqa: E402
import jport_classfile as cfm  # noqa: E402


class CP:
    """Minimal constant-pool + class writer. Code attributes are never written."""

    def __init__(self):
        self.items = [b""]  # index 0 unused; entries are raw bytes incl. tag
        self.slots = 1
        self.cache = {}

    def _add(self, key, raw, width=1):
        if key in self.cache:
            return self.cache[key]
        idx = self.slots
        self.items.append(raw)
        self.slots += width
        self.cache[key] = idx
        return idx

    def utf8(self, s):
        b = s.encode("utf-8")
        return self._add(("u", s), b"\x01" + struct.pack(">H", len(b)) + b)

    def cls(self, internal):
        return self._add(("c", internal), b"\x07" + struct.pack(">H", self.utf8(internal)))

    def string(self, s):
        return self._add(("s", s), b"\x08" + struct.pack(">H", self.utf8(s)))

    def integer(self, v):
        return self._add(("i", v), b"\x03" + struct.pack(">i", v))

    def long(self, v):
        return self._add(("l", v), b"\x05" + struct.pack(">q", v), 2)

    def nat(self, name, desc):
        return self._add(("nt", name, desc),
                         b"\x0c" + struct.pack(">HH", self.utf8(name), self.utf8(desc)))

    def methodref(self, owner, name, desc):
        return self._add(("m", owner, name, desc),
                         b"\x0a" + struct.pack(">HH", self.cls(owner), self.nat(name, desc)))

    def method_handle(self, kind, ref):
        return self._add(("mh", kind, ref), b"\x0f" + struct.pack(">BH", kind, ref))

    def method_type(self, desc):
        return self._add(("mt", desc), b"\x10" + struct.pack(">H", self.utf8(desc)))

    def dynamic(self, tag, bsm, name, desc):
        return self._add(("dyn", tag, bsm, name, desc),
                         bytes([tag]) + struct.pack(">HH", bsm, self.nat(name, desc)))

    def pool_bytes(self):
        return struct.pack(">H", self.slots) + b"".join(self.items)


# ---- annotation element encoders: each returns bytes using the shared pool
def e_str(cp, s):
    return b"s" + struct.pack(">H", cp.utf8(s))


def e_bool(cp, v):
    return b"Z" + struct.pack(">H", cp.integer(1 if v else 0))


def e_enum(cp, tdesc, const):
    return b"e" + struct.pack(">HH", cp.utf8(tdesc), cp.utf8(const))


def e_class(cp, desc):
    return b"c" + struct.pack(">H", cp.utf8(desc))


def e_arr(items):
    return b"[" + struct.pack(">H", len(items)) + b"".join(items)


def e_ann(cp, tdesc, pairs):
    return b"@" + ann(cp, tdesc, pairs)


def ann(cp, tdesc, pairs):
    out = struct.pack(">HH", cp.utf8(tdesc), len(pairs))
    for k, v in pairs:
        out += struct.pack(">H", cp.utf8(k)) + v
    return out


def annotations_attr(cp, anns, visible=False):
    name = "RuntimeVisibleAnnotations" if visible else "RuntimeInvisibleAnnotations"
    body = struct.pack(">H", len(anns)) + b"".join(anns)
    return struct.pack(">HI", cp.utf8(name), len(body)) + body


def build_class(name, super_name="java/lang/Object", interfaces=(), cp=None,
                class_anns=(), methods=(), fields=(), extra_cp=None):
    """methods/fields: list of (name, desc, [annotation bytes]); anns built with the same cp."""
    cp = cp or CP()
    this_i, super_i = cp.cls(name), cp.cls(super_name)
    iface_i = [cp.cls(i) for i in interfaces]
    if extra_cp:
        extra_cp(cp)
    body = struct.pack(">HHH", 0x0001, this_i, super_i)
    body += struct.pack(">H", len(iface_i)) + b"".join(struct.pack(">H", i) for i in iface_i)
    for group in (fields, methods):
        body += struct.pack(">H", len(group))
        for mname, mdesc, anns in group:
            attrs = annotations_attr(cp, anns) if anns else b""
            body += struct.pack(">HHHH", 0x0001, cp.utf8(mname), cp.utf8(mdesc), 1 if anns else 0)
            body += attrs
    if class_anns:
        body += struct.pack(">H", 1) + annotations_attr(cp, list(class_anns))
    else:
        body += struct.pack(">H", 0)
    return b"\xca\xfe\xba\xbe" + struct.pack(">HH", 0, 65) + cp.pool_bytes() + body


def make_mixin_class(internal="com/ex/mixin/FooMixin"):
    cp = CP()
    mixin = ann(cp, "Lorg/spongepowered/asm/mixin/Mixin;",
                [("value", e_arr([e_class(cp, "Lnet/minecraft/client/Minecraft;")]))])
    inject = ann(cp, "Lorg/spongepowered/asm/mixin/injection/Inject;", [
        ("method", e_arr([e_str(cp, "tick")])),
        ("at", e_arr([e_ann(cp, "Lorg/spongepowered/asm/mixin/injection/At;",
                            [("value", e_str(cp, "HEAD"))])])),
        ("cancellable", e_bool(cp, True)),
    ])
    invoker = ann(cp, "Lorg/spongepowered/asm/mixin/gen/Invoker;", [("value", e_str(cp, "doThing"))])

    def extra(c):
        # a Dynamic constant, a MethodHandle and a MethodType plus a Long (2 slots)
        c.long(7)
        mh = c.method_handle(6, c.methodref("net/minecraft/world/phys/AABB", "getSize", "()D"))
        c.method_type("(Lnet/minecraft/core/BlockPos;)V")
        c.dynamic(17, 0, "dyn", "Lnet/minecraft/world/level/Level;")
        c.dynamic(18, 0, "indy", "()Lnet/minecraft/client/gui/GuiGraphics;")
        c.string("key.example.toggle")
        assert mh

    return build_class(
        internal, cp=cp, class_anns=[mixin], extra_cp=extra,
        methods=[("onTick", "()V", [inject]), ("invokeDoThing", "()V", [invoker])])


FABRIC_JSON = {
    "schemaVersion": 1, "id": "examplemod", "version": "1.2.3", "name": "Example",
    "environment": "client",
    "entrypoints": {"client": ["com.ex.ExampleClient"]},
    "mixins": [{"config": "examplemod.mixins.json", "environment": "client"}],
    "depends": {"fabricloader": ">=0.15", "minecraft": "~26.3", "fabric-api": "*"},
}
MIXIN_JSON = {"package": "com.ex.mixin", "client": ["FooMixin"], "mixins": ["MissingMixin"]}


def write_jar(path, files):
    with zipfile.ZipFile(path, "w") as z:
        for n, d in files.items():
            z.writestr(n, d)


class ClassFileTests(unittest.TestCase):
    def test_parse_names_annotations_and_cp_kinds(self):
        cf = cfm.parse_class(make_mixin_class())
        self.assertEqual(cf.name, "com/ex/mixin/FooMixin")
        self.assertEqual(cf.super_name, "java/lang/Object")
        mann = cf.annotations[0]
        self.assertEqual(mann.name, "org.spongepowered.asm.mixin.Mixin")
        self.assertEqual([cfm.descriptor_to_class(d) for d in mann.value("value")],
                         ["net.minecraft.client.Minecraft"])
        inj = [m for m in cf.methods if m["name"] == "onTick"][0]["annotations"][0]
        self.assertEqual(inj.name.rsplit(".", 1)[-1], "Inject")
        self.assertTrue(inj.has("cancellable"))
        refs = set(cf.class_refs())
        self.assertIn("net/minecraft/world/phys/AABB", refs)
        self.assertIn("key.example.toggle", cf.strings())

    def test_bad_magic(self):
        with self.assertRaises(cfm.ClassFormatError):
            cfm.parse_class(b"not a class file at all")

    def test_mutf8(self):
        self.assertEqual(cfm.decode_mutf8(b"a\xc0\x80b"), "a\x00b")


class AnalyzeFabricTests(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        self.addCleanup(self.tmp.cleanup)
        self.jar = os.path.join(self.tmp.name, "examplemod.jar")
        write_jar(self.jar, {
            "fabric.mod.json": json.dumps(FABRIC_JSON),
            "examplemod.mixins.json": json.dumps(MIXIN_JSON),
            "com/ex/mixin/FooMixin.class": make_mixin_class(),
            "assets/examplemod/lang/en_us.json": json.dumps({"key.example.toggle": "Toggle"}),
            "assets/examplemod/textures/gui/a.png": b"x",
        })

    def test_end_to_end(self):
        a = ja.analyze_jar(self.jar)
        self.assertEqual(a["loader"], "fabric")
        self.assertEqual(a["mod"]["id"], "examplemod")
        self.assertEqual(a["names"], "mojang")
        self.assertEqual(a["class_count"], 1)
        self.assertEqual(len(a["mixins"]), 1)
        m = a["mixins"][0]
        self.assertEqual(m["class"], "com.ex.mixin.FooMixin")
        self.assertEqual(m["side"], "client")
        self.assertEqual(m["targets"], ["net.minecraft.client.Minecraft"])
        self.assertEqual(len(m["injectors"]), 1)
        i = m["injectors"][0]
        self.assertEqual((i["kind"], i["method"], i["cancellable"]), ("Inject", ["tick"], True))
        self.assertEqual(i["at"][0]["value"], "HEAD")
        self.assertEqual(m["accessors"][0]["kind"], "Invoker")
        self.assertTrue(any("MissingMixin" in w for w in a["warnings"]))
        refs = dict(a["minecraft_refs"])
        self.assertIn("net.minecraft.world.phys.AABB", refs)
        self.assertTrue(a["features"]["keybinds"])
        self.assertEqual(len(a["sha1"]), 40)

    def test_schema_keys(self):
        a = ja.analyze_jar(self.jar)
        for k in ("jar", "sha1", "loader", "mc_version", "names", "mod", "kotlin", "nested_jars",
                  "mixins", "fabric_api", "fabric_api_modules", "neoforge_events",
                  "minecraft_refs", "libraries", "features", "assets", "data", "class_count",
                  "warnings"):
            self.assertIn(k, a)
        json.dumps(a)  # must be serialisable

    def test_cli_writes_analysis_and_summary(self):
        out = os.path.join(self.tmp.name, "out")
        buf = io.StringIO()
        old, sys.stdout = sys.stdout, buf
        try:
            rc = ja.main([self.tmp.name, "--out", out])
        finally:
            sys.stdout = old
        self.assertEqual(rc, 0)
        self.assertTrue(os.path.exists(os.path.join(out, "examplemod.analysis.json")))
        self.assertIn("examplemod", buf.getvalue())

    def test_cli_survives_corrupt_jar(self):
        bad = os.path.join(self.tmp.name, "bad.jar")
        with open(bad, "wb") as f:
            f.write(b"this is not a zip")
        out = os.path.join(self.tmp.name, "out2")
        old, sys.stdout = sys.stdout, io.StringIO()
        try:
            rc = ja.main([self.tmp.name, "--out", out])
        finally:
            sys.stdout = old
        self.assertEqual(rc, 1)
        self.assertTrue(os.path.exists(os.path.join(out, "examplemod.analysis.json")))


class AnalyzeForgeTests(unittest.TestCase):
    def test_neoforge_toml(self):
        toml = (
            'modLoader="javafml"\nloaderVersion="[1,)"\nlicense="MIT"\n'
            '[[mods]]\nmodId="neomod"\nversion="2.0"\ndisplayName="Neo Mod"\n'
            '[[dependencies.neomod]]\nmodId="minecraft"\ntype="required"\nversionRange="[1.21.1,1.22)"\n'
            'ordering="NONE"\nside="BOTH"\n'
        )
        with tempfile.TemporaryDirectory() as d:
            jar = os.path.join(d, "neomod.jar")
            write_jar(jar, {"META-INF/neoforge.mods.toml": toml})
            a = ja.analyze_jar(jar)
        self.assertEqual(a["loader"], "neoforge")
        self.assertEqual(a["mod"]["id"], "neomod")
        self.assertEqual(a["class_count"], 0)


class RealCorpusTests(unittest.TestCase):
    def test_real_jars(self):
        mods = os.environ.get("JPORT_CORPUS")  # a folder of real mod jars
        jars = sorted(glob.glob(os.path.join(mods, "*.jar"))) if mods else []
        if not jars:
            self.skipTest("corpus not present")
        for j in jars[:5]:
            a = ja.analyze_jar(j)
            self.assertIn(a["loader"], ("fabric", "quilt", "forge", "neoforge", "unknown"))
            json.dumps(a)


if __name__ == "__main__":
    unittest.main()
