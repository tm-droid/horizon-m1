import json, re, unittest
from pathlib import Path
import gen_coverage
HERE = Path(__file__).resolve().parent
SRC = HERE / "src"
class Coverage(unittest.TestCase):
    def setUp(self): self.data = json.loads((HERE / "coverage.json").read_text())
    def test_table_is_current(self):
        self.assertEqual((HERE / "coverage.json").read_text(), gen_coverage.render(gen_coverage.build()), "run gen_coverage.py")
    def test_every_rust_path_exists(self):
        entries = [(k, v["rust"]) for k, v in {**self.data["members"], **self.data["classes"]}.items()]
        self.assertTrue(entries)
        for key, rust in entries:
            parts = rust.split("::")
            self.assertEqual(parts[0], "compat", key)
            p = SRC.joinpath(*parts[1:-1])
            f = p.with_suffix(".rs") if p.with_suffix(".rs").exists() else p / "mod.rs"
            self.assertTrue(f.exists(), f"{key}: no module for {rust}")
            self.assertRegex(f.read_text(), rf"pub\s+(?:const\s+)?(?:fn|static)\s+{parts[-1]}\b", key)
    def test_hook_shape(self):
        self.assertEqual([h["method"] for h in self.data["hooks"]], ["item_tooltip"])
if __name__ == "__main__": unittest.main()
