"""build-m1-f1bb66f.py: staging a converted mod into the workspace and the generated game crate."""
import importlib.util
import shutil
import sys
import tempfile
import tomllib
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
SCRIPT = ROOT / "outputs/horizon-runtime/build-m1-f1bb66f.py"
SAMPLE = ROOT / "mods/samples/m1_durability_numbers"

spec = importlib.util.spec_from_file_location("build_m1", SCRIPT)
build = importlib.util.module_from_spec(spec)
sys.modules["build_m1"] = build
spec.loader.exec_module(build)


class StageTests(unittest.TestCase):
    def setUp(self):
        self.work = Path(tempfile.mkdtemp())
        (self.work / "crates").mkdir()
        (self.work / "Cargo.toml").write_text('[workspace]\nmembers = [\n    "crates/a",\n]\n')

    def tearDown(self):
        shutil.rmtree(self.work, ignore_errors=True)

    def test_sample_is_a_native_package(self):
        self.assertEqual(build.manifest_of(SAMPLE),
                         {"id": "m1_durability_numbers", "version": "1.0.0", "side": "Client"})

    def test_stage_points_the_mod_at_the_workspace_sdk(self):
        m = build.stage_mod(self.work, SAMPLE, 0)
        cargo = tomllib.loads((self.work / "m1-mods/m1_durability_numbers/Cargo.toml").read_text())
        self.assertEqual(cargo["package"]["name"], "m1-mod-m1-durability-numbers")
        self.assertEqual(cargo["dependencies"]["horizon-mod-api"]["path"], "../../crates/horizon-mod-api")
        self.assertEqual(m["crate"], "m1_mod_0")
        # The SDK copy the launcher stages is not carried in.
        self.assertFalse((self.work / "m1-mods/m1_durability_numbers/.horizon").exists())

    def test_game_crate_links_every_mod(self):
        mods = [build.stage_mod(self.work, SAMPLE, 0)]
        cargo, main = build.game_crate(mods)
        deps = tomllib.loads(cargo)["dependencies"]
        self.assertEqual(deps["m1_mod_0"], {"package": "m1-mod-m1-durability-numbers",
                                            "path": "../../m1-mods/m1_durability_numbers"})
        self.assertIn('mod_api::ModEntry::new("m1_durability_numbers", m1_mod_0::hooks()),', main)
        self.assertIn('BuiltMod { id: "m1_durability_numbers", version: "1.0.0", side: mod_api::Side::Client },',
                      main)
        self.assertIn("horizon_official::register();", main)

    def test_member_added_once(self):
        build.add_member(self.work)
        build.add_member(self.work)
        text = (self.work / "Cargo.toml").read_text()
        self.assertEqual(text.count('"crates/horizon-m1-game"'), 1)

    def test_mods_table_rows(self):
        rows = build.read_mods(ROOT / "outputs/horizon-runtime/m1-mods-f1bb66f.tsv")
        ids = [r["id"] for r in rows]
        self.assertEqual(len(ids), len(set(ids)))
        self.assertIn("m1_durability_numbers", ids)
        for r in rows:
            self.assertIn(r["kind"], {"jport", "native", "builtin", "port", "wasm"}, r)

    def test_stack_patches_exist(self):
        for n in build.stack_names(ROOT / "outputs/horizon-native/m1-f1bb66f-stack.txt"):
            self.assertTrue((ROOT / f"outputs/horizon-native/{n}-f1bb66f/{n}.patch").exists(), n)


if __name__ == "__main__":
    unittest.main()
