import glob
import io
import os
import shutil
import struct
import subprocess
import sys
import tempfile
import unittest
import zipfile

sys.path.insert(0, os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
import jport_bytecode as bc  # noqa: E402

JAVAC = shutil.which("javac")
SRC = """
package t;
public class Fx {
    public static final int K = 1234567;
    static final long L = 9000000000L;
    static final String S = "hi";
    public int sw(int x) {
        switch (x) { case 1: return 10; case 2: return 20; case 3: return 30; default: return -1; }
    }
    public int lk(int x) {
        switch (x) { case 5: return 1; case 500: return 2; case 90000: return 3; default: return 0; }
    }
    public String tc(String s) {
        try { return s.trim(); } catch (NullPointerException e) { return "n"; } finally { s = null; }
    }
    public Object consts() { Object[] a = {3.5f, 2.25d, 77777777777L, 100000, String.class, "str"}; return a; }
    public Runnable lam(String q) { return () -> System.out.println("x" + q); }
    public int[][] arr() { return new int[2][3]; }
    public int big(long a, double b, int c) { int i = c; i += 1000; return i; }
}
"""


@unittest.skipUnless(JAVAC, "no javac")
class JavacFixture(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.tmp = tempfile.mkdtemp()
        os.makedirs(os.path.join(cls.tmp, "t"))
        src = os.path.join(cls.tmp, "t", "Fx.java")
        open(src, "w").write(SRC)
        r = subprocess.run([JAVAC, "--release", "21", "-g", "-d", cls.tmp, src], capture_output=True, text=True)
        if r.returncode:
            raise unittest.SkipTest("javac failed: " + r.stderr[:200])
        cls.data = open(os.path.join(cls.tmp, "t", "Fx.class"), "rb").read()
        cls.c = bc.parse_class_bytes(cls.data)
        cls.m = {m.name: m for m in cls.c.methods}

    @classmethod
    def tearDownClass(cls):
        shutil.rmtree(cls.tmp, ignore_errors=True)

    def ops(self, name):
        return [(op, o) for _pc, op, o in self.m[name].code.instructions]

    def test_header(self):
        self.assertEqual(self.c.name, "t/Fx")
        self.assertEqual(self.c.super_name, "java/lang/Object")
        self.assertEqual(self.c.major, 65)
        self.assertTrue(self.c.access & 0x0001)

    def test_constant_values(self):
        f = {x.name: x.constant_value for x in self.c.fields}
        self.assertEqual(f["K"], bc.Const("int", 1234567))
        self.assertEqual(f["L"], bc.Const("long", 9000000000))
        self.assertEqual(f["S"], bc.Const("String", "hi"))

    def test_tableswitch(self):
        sw = [(pc, o) for pc, op, o in self.m["sw"].code.instructions if op == "tableswitch"]
        self.assertEqual(len(sw), 1)
        pc, (dflt, low, high, targets) = sw[0]
        self.assertEqual((low, high, len(targets)), (1, 3, 3))
        pcs = {p for p, _, _ in self.m["sw"].code.instructions}
        self.assertTrue(set(targets + [dflt]) <= pcs)
        # padding: first offset is at the next 4-aligned position after the opcode
        self.assertEqual(self.m["sw"].code.code_length, self.m["sw"].code.instructions[-1][0] + 1)

    def test_lookupswitch(self):
        ls = [o for _pc, op, o in self.m["lk"].code.instructions if op == "lookupswitch"]
        self.assertEqual([m for m, _ in ls[0][1]], [5, 500, 90000])

    def test_exception_table_and_lines(self):
        code = self.m["tc"].code
        catches = {e.catch for e in code.exceptions}
        self.assertIn("java/lang/NullPointerException", catches)
        self.assertIn(None, catches)  # finally
        for e in code.exceptions:
            self.assertLess(e.start, e.end)
            self.assertIn(e.handler, {p for p, _, _ in code.instructions})
        self.assertTrue(code.lines)

    def test_ldc_kinds(self):
        kinds = {o[0].kind: o[0].value for op, o in self.ops("consts") if op.startswith("ldc")}
        self.assertEqual(kinds["float"], 3.5)
        self.assertEqual(kinds["double"], 2.25)
        self.assertEqual(kinds["long"], 77777777777)
        self.assertEqual(kinds["Class"], "java/lang/String")
        self.assertEqual(kinds["String"], "str")
        self.assertEqual(kinds["int"], 100000)

    def test_invokedynamic_and_bootstrap(self):
        ind = [o for op, o in self.ops("lam") if op == "invokedynamic"]
        self.assertEqual(len(ind), 1)
        idx, name, desc = ind[0]
        self.assertEqual((name, desc), ("run", "(Ljava/lang/String;)Ljava/lang/Runnable;"))
        bm = self.c.bootstrap_methods[idx]
        self.assertEqual(bm.handle.owner, "java/lang/invoke/LambdaMetafactory")
        self.assertEqual(bm.handle.name, "metafactory")
        self.assertEqual(bm.handle.kind, 6)
        impl = [a.value for a in bm.args if a.kind == "MethodHandle"][0]
        self.assertEqual((impl.owner, impl.desc), ("t/Fx", "(Ljava/lang/String;)V"))
        self.assertTrue(impl.name.startswith("lambda$lam$"))

    def test_multianewarray_and_wide_free(self):
        self.assertIn(("multianewarray", ("[[I", 2)), self.ops("arr"))

    def test_member_refs(self):
        refs = self.c.member_refs()
        self.assertIn(("getstatic", "java/lang/System", "out", "Ljava/io/PrintStream;"), {r for r in refs} | refs)
        self.assertIn(("invokevirtual", "java/lang/String", "trim", "()Ljava/lang/String;"), refs)

    def test_jar_with_nested(self):
        inner = io.BytesIO()
        with zipfile.ZipFile(inner, "w") as z:
            z.writestr("t/Fx.class", self.data)
        path = os.path.join(self.tmp, "x.jar")
        with zipfile.ZipFile(path, "w") as z:
            z.writestr("t/Fx.class", self.data)
            z.writestr("META-INF/jars/lib.jar", inner.getvalue())
        got = bc.load_jar(path)
        self.assertEqual(sorted(c.jar for c in got), ["", "META-INF/jars/lib.jar"])


class RawDecode(unittest.TestCase):
    """Hand-assembled bytes; the expected values come from the JVM spec, not from the decoder."""

    def dec(self, b, pool=None):
        return bc.decode_code(bytes(b), pool)

    def test_simple(self):
        self.assertEqual(self.dec([0x10, 0xFE, 0x11, 0x01, 0x00, 0x84, 0x05, 0xFF, 0xB1]),
                         [(0, "bipush", (-2,)), (2, "sipush", (256,)), (5, "iinc", (5, -1)), (8, "return", ())])

    def test_branch_absolute(self):
        # goto -3 at pc 3 -> pc 0 ; ifeq +5 at pc 0 -> 5
        self.assertEqual(self.dec([0x99, 0x00, 0x05, 0xA7, 0xFF, 0xFD])[:2], [(0, "ifeq", (5,)), (3, "goto", (0,))])

    def test_wide(self):
        self.assertEqual(self.dec([0xC4, 0x15, 0x01, 0x00, 0xC4, 0x84, 0x01, 0x00, 0xFF, 0x38]),
                         [(0, "iload", (256,)), (4, "iinc", (256, -200))])

    def test_tableswitch_padding(self):
        # opcode at pc 1 -> pad to offset 4; default +20, low 0, high 1, offsets +10,+12
        code = [0x00, 0xAA, 0, 0] + list(struct.pack(">iiiii", 20, 0, 1, 10, 12))
        self.assertEqual(self.dec(code)[1], (1, "tableswitch", (21, 0, 1, [11, 13])))

    def test_lookupswitch_padding(self):
        code = [0xAB, 0, 0, 0] + list(struct.pack(">iiiiii", 8, 2, -5, 16, 7, 24))
        self.assertEqual(self.dec(code), [(0, "lookupswitch", (8, [(-5, 16), (7, 24)]))])

    def test_newarray(self):
        self.assertEqual(self.dec([0xBC, 0x0A]), [(0, "newarray", ("int",))])

    def test_unknown_opcode_names_pc(self):
        with self.assertRaisesRegex(ValueError, "0xca at pc 1"):
            self.dec([0x00, 0xCA])

    def test_truncated(self):
        with self.assertRaisesRegex(ValueError, "truncated"):
            self.dec([0x11, 0x01])

    def test_every_opcode_name_present(self):
        self.assertEqual(len(bc.OPCODES), 202)
        self.assertEqual((bc.OPCODES["nop"], bc.OPCODES["invokedynamic"], bc.OPCODES["jsr_w"]), (0, 186, 201))


class Descriptors(unittest.TestCase):
    def test_method_desc(self):
        self.assertEqual(bc.parse_method_desc("(IJLjava/lang/String;[[DZ)V"),
                         (["I", "J", "Ljava/lang/String;", "[[D", "Z"], "V"))
        self.assertEqual(bc.parse_method_desc("()[Lfoo/Bar;"), ([], "[Lfoo/Bar;"))

    def test_slots(self):
        self.assertEqual([bc.type_slots(t) for t in ("I", "J", "D", "[J", "Lx;", "V")], [1, 2, 2, 1, 1, 0])
        self.assertEqual(bc.method_arg_slots("(IJDLjava/lang/Object;)V"), 1 + 2 + 2 + 1)

    def test_bad(self):
        for bad in ("I", "(I", "(Q)V", "(Lfoo)V", "()VV"):
            with self.assertRaises(bc.BytecodeError):
                bc.parse_method_desc(bad)

    def test_malformed_class(self):
        with self.assertRaises(bc.BytecodeError):
            bc.parse_class_bytes(b"\xca\xfe\xba\xbe\x00")


if __name__ == "__main__":
    unittest.main()
