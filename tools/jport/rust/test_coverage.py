import json
import re
import unittest
from pathlib import Path

import gen_coverage

HERE = Path(__file__).resolve().parent
SRC = HERE / "jrt" / "src"
KEY = re.compile(r"^[\w/$]+\.(<init>|<clinit>|\w+)(\(.*\).+|:.+)$")

# What Durability Tooltip 1.1.6 (docs/jport-convert.md, Milestone 1) needs from the Java library.
DURABILITY = [
    "java/lang/Enum.ordinal()I", "java/lang/Enum.name()Ljava/lang/String;",
    "java/lang/Enum.valueOf(Ljava/lang/Class;Ljava/lang/String;)Ljava/lang/Enum;",
    "java/lang/String.split(Ljava/lang/String;)[Ljava/lang/String;",
    "java/lang/String.trim()Ljava/lang/String;",
    "java/lang/String.matches(Ljava/lang/String;)Z",
    "java/lang/String.equals(Ljava/lang/Object;)Z",
    "java/lang/Integer.toString(I)Ljava/lang/String;",
    "java/lang/Math.round(F)I",
    "java/lang/Boolean.valueOf(Z)Ljava/lang/Boolean;",
    "java/lang/Boolean.booleanValue()Z",
    "java/util/function/Supplier.get()Ljava/lang/Object;",
    "java/util/HashSet.<init>()V",
    "java/util/HashSet.add(Ljava/lang/Object;)Z",
    "java/util/HashSet.contains(Ljava/lang/Object;)Z",
    "java/util/Arrays.stream([Ljava/lang/Object;)Ljava/util/stream/Stream;",
    "java/util/stream/Stream.filter(Ljava/util/function/Predicate;)Ljava/util/stream/Stream;",
    "java/util/stream/Stream.map(Ljava/util/function/Function;)Ljava/util/stream/Stream;",
    "java/util/stream/Stream.forEach(Ljava/util/function/Consumer;)V",
    "java/util/function/Predicate.test(Ljava/lang/Object;)Z",
    "java/util/function/Function.apply(Ljava/lang/Object;)Ljava/lang/Object;",
    "java/util/function/Consumer.accept(Ljava/lang/Object;)V",
    "java/lang/Object.<init>()V",
    "java/lang/Object.equals(Ljava/lang/Object;)Z",
    "java/lang/Object.hashCode()I",
    "java/lang/Object.toString()Ljava/lang/String;",
]


def items(path):
    t = path.read_text()
    out = set(re.findall(r"pub\s+(?:const\s+)?(?:fn|const|static)\s+(\w+)", t)) | set(re.findall(r"class!\(\s*(\w+)", t))
    for m in re.finditer(r"^exc!\(([^)]*)\);", t, re.M):
        a = [x.strip() for x in m.group(1).split(",")]
        out |= {a[0], a[3], a[4], a[5]}
    return out


class Coverage(unittest.TestCase):
    def setUp(self):
        self.data = json.loads((HERE / "coverage.json").read_text())

    def test_table_is_current(self):
        self.assertEqual((HERE / "coverage.json").read_text(), gen_coverage.render(gen_coverage.build()), "run gen_coverage.py")

    def test_every_rust_path_exists(self):
        entries = [(k, v["rust"]) for k, v in {**self.data["members"], **self.data["classes"]}.items()]
        self.assertTrue(entries)
        for key, rust in entries:
            parts = rust.split("::")
            self.assertEqual(parts[0], "jrt", key)
            path = SRC / "mod.rs" if len(parts) == 2 else SRC / f"{parts[1]}.rs"
            self.assertTrue(path.exists(), f"{key}: no module for {rust}")
            self.assertIn(parts[-1], items(path), f"{key}: {rust} not found")

    def test_key_shape_and_kinds(self):
        for key, v in self.data["members"].items():
            self.assertRegex(key, KEY)
            self.assertIn(v["kind"], {"virtual", "static", "ctor", "field"}, key)
            self.assertEqual(v["receiver"], v["kind"] == "virtual", key)

    def test_class_hierarchy_resolves(self):
        classes = self.data["classes"]
        for name, c in classes.items():
            for ref in ([c["super"]] if c["super"] else []) + c["interfaces"]:
                self.assertIn(ref, classes, f"{name} -> {ref}")

    def test_durability_tooltip_surface(self):
        keys = set(self.data["members"])
        missing = [k for k in DURABILITY if k not in keys]
        self.assertEqual(missing, [])


if __name__ == "__main__":
    unittest.main()
