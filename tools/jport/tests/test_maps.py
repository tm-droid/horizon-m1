import json
import os
import unittest

HERE = os.path.dirname(os.path.abspath(__file__))
ROOT = os.path.dirname(HERE)
SRC = os.environ.get(
    "JPORT_HORIZON_SRC",
    os.path.expanduser("~/Developer/Horizon/outputs/horizon-src-nightly/nightly-2026-11-22-f1bb66f"),
)


def load(rel):
    with open(os.path.join(ROOT, rel)) as f:
        return json.load(f)


class MapTests(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cat = load("data/hooks.json")
        cls.hooks = {h["name"] for h in cat["hooks"] + cat.get("fragment_hooks", [])}
        cls.helpers = {h["name"] for h in cat["helpers"]}
        cls.fabric = load("maps/fabric-events.json")["entries"]
        cls.mixins = load("maps/mixin-targets.json")["entries"]
        cls.builtin = load("maps/builtin.json")

    def test_fabric_schema(self):
        self.assertGreaterEqual(len(self.fabric), 80)
        for e in self.fabric:
            self.assertIn(e["confidence"], ("exact", "close", "partial", "missing"))
            self.assertTrue(e["fabric"].startswith("net.fabricmc."))
            self.assertIsInstance(e["hooks"], list)
            if e["hooks"]:
                self.assertNotEqual(e.get("status"), "missing")
            else:
                self.assertTrue(e.get("status") == "missing" or e.get("helper") or e.get("registrar") or e.get("host"))
            if e.get("status") == "missing":
                self.assertTrue(e["note"])

    def test_fabric_hooks_exist(self):
        for e in self.fabric:
            for h in e["hooks"]:
                self.assertIn(h, self.hooks, e["fabric"])
            if e.get("helper"):
                self.assertIn(e["helper"], self.helpers, e["fabric"])

    def test_mixin_schema_and_hooks(self):
        self.assertGreaterEqual(len({e["class"] for e in self.mixins}), 60)
        for e in self.mixins:
            self.assertTrue(e["class"].startswith(("net.minecraft.", "com.mojang.")), e["class"])
            self.assertIn(e["confidence"], ("exact", "close", "partial"))
            self.assertIsInstance(e["methods"], list)
            for h in e["hooks"]:
                self.assertIn(h, self.hooks, e["class"])

    def test_rust_targets_exist(self):
        if not os.path.isdir(SRC):
            self.skipTest("Horizon source not found: " + SRC)
        for e in self.mixins:
            for t in e["rust_targets"]:
                self.assertTrue(os.path.exists(os.path.join(SRC, t.split("#")[0])), t)

    def test_builtin_schema(self):
        for k, v in self.builtin.items():
            self.assertIn(v["status"], ("builtin", "native-mod", "library", "not-needed"), k)
            self.assertTrue(v["by"] and v["note"], k)
        for k in ("sodium", "lithium", "iris", "fabric-api", "voicechat", "architectury"):
            self.assertIn(k, self.builtin)

    def test_template_placeholders(self):
        t = os.path.join(ROOT, "data/trait-template")
        for rel in ("horizon-mod.toml", "Cargo.toml", "src/lib.rs", ".gitignore", "README.md"):
            self.assertTrue(os.path.isfile(os.path.join(t, rel)), rel)
        with open(os.path.join(t, "horizon-mod.toml")) as f:
            s = f.read()
        for p in ("{{mod_id}}", "{{name}}", "{{horizon_commit}}", "{{mixins_commit}}"):
            self.assertIn(p, s)


if __name__ == "__main__":
    unittest.main()
