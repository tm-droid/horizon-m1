import json
import os
import shutil
import subprocess
import sys
import tempfile
import unittest
import zipfile
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent.parent))
import jport_convert as cv  # noqa: E402
import jport_package as pk  # noqa: E402
import jport_verify  # noqa: E402

JAVAC = "/Library/Java/JavaVirtualMachines/temurin-25.jdk/Contents/Home/bin/javac"
JAVAC = JAVAC if os.path.exists(JAVAC) else shutil.which("javac")
JPORT = Path(__file__).resolve().parent.parent / "jport.py"

SRC = {
    "Mod": "public class Mod { public void onInitialize() { Math.abs(-1); } }",
    "ModClient": "public class ModClient { public void onInitializeClient() { Math.abs(-2); } }",
    "Bad": "public class Bad { public void onInitialize() { Math.abs(-1); Math.floorMod(1, 2); } }",
}
SIG = "fn item_tooltip(&self, host: &dyn ClientHost, event: &mut ItemTooltipEvent<'_>)"
COVERAGE = {
    "classes": {"java/lang/Object": "x", "java/lang/Math": "x"},
    "members": {"java/lang/Object.<init>()V": {"rust": "x", "kind": "ctor"},
                "java/lang/Math.abs(I)I": {"rust": "jrt::abs"}},
    "hooks": [
        {"trigger": "java/lang/Math.abs(I)I", "method": "item_tooltip", "signature": SIG,
         "body": "compat::fabric::item_tooltip::dispatch(host, event)"},
        {"trigger": "java/lang/Math.max(II)I", "method": "block_broken",
         "signature": "fn block_broken(&self)", "body": "unreachable!()"},
    ],
}


@unittest.skipUnless(JAVAC and os.path.exists(JAVAC), "javac not found")
class PackageTests(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.tmp = Path(tempfile.mkdtemp())
        cls.classes = cls.tmp / "classes"
        cls.classes.mkdir()
        for n, s in SRC.items():
            (cls.tmp / (n + ".java")).write_text(s)
            subprocess.run([JAVAC, "--release", "21", "-d", cls.classes, cls.tmp / (n + ".java")], check=True)
        cls.cov = cls.tmp / "cov"
        (cls.cov / "compat").mkdir(parents=True)
        (cls.cov / "compat" / "coverage.json").write_text(json.dumps(COVERAGE))
        cls.compat = cls.tmp / "compat_src"
        cls.compat.mkdir()
        (cls.compat / "mod.rs").write_text("pub mod runtime {}\n")
        cls.jrt = cls.tmp / "jrt_src"
        cls.jrt.mkdir()
        (cls.jrt / "mod.rs").write_text("// jrt\n")

    @classmethod
    def tearDownClass(cls):
        shutil.rmtree(cls.tmp, ignore_errors=True)

    def jar(self, name, env="client", main="Mod", classes=("Mod", "ModClient")):
        meta = {"schemaVersion": 1, "id": "demo-mod", "version": "1.2.3", "name": "Demo", "description": "d",
                "license": "MIT", "environment": env,
                "entrypoints": {"main": [main], "client": [{"value": "ModClient"}]}}
        p = self.tmp / name
        with zipfile.ZipFile(p, "w") as z:
            z.writestr("fabric.mod.json", json.dumps(meta))
            z.writestr("assets/demo-mod/lang/en_us.json", '{"a":"b","n":"%1$d / %2$d, %d, %.1f%%, %s"}')
            z.writestr("demo.mixins.json", "{}")
            for c in classes:
                z.write(self.classes / (c + ".class"), c + ".class")
        return p

    def write(self, jar, out, env_emit=None, **kw):
        calls = []

        def emit(prog, cov, src, eps):
            calls.append((sorted(prog.classes), src, eps))
            src.mkdir(exist_ok=True)
            (src / "mod.rs").write_text("pub fn entrypoints() {}\n")
        pk.write_package(jar, out, emit=emit, coverage_root=self.cov, table=None,
                         jrt_src=self.jrt, compat_src=self.compat, **kw)
        return calls

    def test_client_package(self):
        out = self.tmp / "o1"
        calls = self.write(self.jar("a.jar"), out)
        manifest = (out / "horizon-mod.toml").read_text()
        for s in ('id = "demo_mod"', 'version = "1.2.3"', 'side = "client"'):
            self.assertIn(s, manifest)
        # %d/%f fields become %s on copy, as vanilla's Language.loadFromJson does when it loads the file
        self.assertEqual((out / "assets/demo-mod/lang/en_us.json").read_text(),
                         '{"a":"b","n":"%1$s / %2$s, %s, %s%%, %s"}')
        self.assertFalse((out / "demo.mixins.json").exists())
        lib = (out / "src/lib.rs").read_text()
        self.assertIn(SIG + " {\n        compat::fabric::item_tooltip::dispatch(host, event)", lib)
        self.assertNotIn("block_broken", lib)
        self.assertIn("fn register(&self, r: &mut dyn Registrar, cx: &RegistrationContext)", lib)
        self.assertIn('compat::runtime::register(r, cx, "demo-mod", r#gen::entrypoints)', lib)
        self.assertEqual(calls[0][2], [("Mod", "onInitialize"), ("ModClient", "onInitializeClient")])
        self.assertTrue((out / "src/jrt/mod.rs").exists() and (out / "src/compat/mod.rs").exists())
        self.assertIn("sha256", (out / "PROVENANCE.md").read_text())
        res = jport_verify.verify(out, {})
        self.assertTrue(res["ok"], [c for c in res["checks"] if not c["ok"]])
        r = subprocess.run([sys.executable, str(JPORT), "verify", str(out)], capture_output=True, text=True)
        self.assertEqual(r.returncode, 0, r.stdout + r.stderr)

    def test_missing_reference_listed(self):
        jar = self.jar("b.jar", main="Bad", classes=("Bad", "ModClient"))
        with self.assertRaises(pk.MissingError) as cm:
            self.write(jar, self.tmp / "o2")
        self.assertIn("java/lang/Math.floorMod(II)I", str(cm.exception))

    def test_server_drops_client_parts(self):
        out = self.tmp / "o3"
        calls = self.write(self.jar("c.jar", env="server"), out)
        self.assertEqual(calls[0][2], [("Mod", "onInitialize")])
        self.assertIn('side = "server"', (out / "horizon-mod.toml").read_text())
        self.assertNotIn("item_tooltip", (out / "src/lib.rs").read_text())

    def test_compat_missing(self):
        with self.assertRaisesRegex(cv.ConvertError, "compat layer missing"):
            pk.write_package(self.jar("d.jar"), self.tmp / "o4", emit=lambda *a: None, coverage_root=self.cov,
                             table=None, compat_src=self.tmp / "nope")

    def test_unsupported_loader(self):
        p = self.tmp / "q.jar"
        with zipfile.ZipFile(p, "w") as z:
            z.writestr("quilt.mod.json", "{}")
        with self.assertRaisesRegex(cv.ConvertError, "not supported yet"):
            pk.read_metadata(p)


if __name__ == "__main__":
    unittest.main()
