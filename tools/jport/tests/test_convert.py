import glob
import os
import shutil
import subprocess
import sys
import tempfile
import unittest
import zipfile

sys.path.insert(0, os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
import jport_convert as cv  # noqa: E402
import jport_mappings  # noqa: E402

JAVAC = "/Library/Java/JavaVirtualMachines/temurin-25.jdk/Contents/Home/bin/javac"
JAVAC = JAVAC if os.path.exists(JAVAC) else shutil.which("javac")
FIX = os.path.join(os.path.dirname(os.path.abspath(__file__)), "fixtures", "convert")

COV = cv.Coverage(
    classes={
        "java/lang/Object": {"rust": "jrt::Object"},
        "java/lang/String": {"rust": "jrt::JString", "super": "java/lang/Object"},
        "java/lang/Integer": {"rust": "jrt::Integer", "super": "java/lang/Object"},
        "java/lang/NumberFormatException": {"rust": "jrt::Nfe", "super": "java/lang/IllegalArgumentException"},
        "java/lang/IllegalArgumentException": {"rust": "jrt::Iae", "super": "java/lang/RuntimeException"},
        "java/lang/RuntimeException": {"rust": "jrt::Re", "super": "java/lang/Throwable"},
        "java/lang/Throwable": {"rust": "jrt::Throwable", "super": "java/lang/Object"},
        "java/util/AbstractList": {"rust": "jrt::AL", "super": "java/lang/Object", "interfaces": ["java/util/List"]},
        "java/util/ArrayList": {"rust": "jrt::ArrayList", "super": "java/util/AbstractList"},
        "java/util/LinkedList": {"rust": "jrt::LinkedList", "super": "java/util/AbstractList"},
        "java/util/List": {"rust": "jrt::List", "interface": True, "interfaces": ["java/util/Collection"]},
        "java/util/Collection": {"rust": "jrt::Collection", "interface": True},
        "java/util/stream/Stream": {"rust": "jrt::Stream", "interface": True},
        "java/util/function/Supplier": {"rust": "jrt::Supplier", "interface": True},
    },
    members={
        "java/util/Collection.stream()Ljava/util/stream/Stream;": {"rust": "jrt::coll_stream", "kind": "virtual"},
        "java/util/stream/Stream.count()J": {"rust": "jrt::stream_count", "kind": "virtual"},
        "java/lang/String.length()I": {"rust": "jrt::s_len", "kind": "virtual"},
        "java/lang/String.valueOf(I)Ljava/lang/String;": {"rust": "jrt::s_vi", "kind": "static"},
        "java/lang/Object.<init>()V": {"rust": "jrt::obj_new", "kind": "ctor"},
        "java/util/ArrayList.<init>()V": {"rust": "jrt::al_new", "kind": "ctor"},
        "java/util/LinkedList.<init>()V": {"rust": "jrt::ll_new", "kind": "ctor"},
        "java/lang/NumberFormatException.<init>()V": {"rust": "x", "kind": "ctor"},
    },
)


@unittest.skipUnless(JAVAC and os.path.exists(JAVAC), "javac not found")
class ConvertTests(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.tmp = tempfile.mkdtemp()
        out = os.path.join(cls.tmp, "out")
        os.mkdir(out)
        subprocess.run([JAVAC, "--release", "21", "-d", out, os.path.join(FIX, "Fx.java")], check=True)
        cls.jar = os.path.join(cls.tmp, "fx.jar")
        with zipfile.ZipFile(cls.jar, "w") as z:
            for f in glob.glob(out + "/*.class"):
                z.write(f, os.path.basename(f))
        cls.prog = cv.load_program(cls.jar, table=None)

    @classmethod
    def tearDownClass(cls):
        shutil.rmtree(cls.tmp, ignore_errors=True)

    def ir(self, name, cov=COV):
        return cv.analyze(self.prog, "Fx", next(m for m in self.prog.classes["Fx"].methods if m.name == name), cov)

    def ops(self, ir, op):
        return [ir.insns[pc] for pc in ir.order if ir.insns[pc].op == op]

    def test_loop_blocks(self):
        ir = self.ir("loop")
        self.assertGreaterEqual(len(ir.blocks), 5)
        # a back edge exists: some block has a successor with a smaller start
        self.assertTrue(any(ir.blocks[s].start <= b.start for b in ir.blocks for s in b.succs))
        cond = [b for b in ir.blocks if len(b.succs) == 2]
        self.assertGreaterEqual(len(cond), 2)
        ret = [b for b in ir.blocks if not b.succs]
        self.assertEqual(len(ret), 1)
        self.assertTrue(all(b.reachable for b in ir.blocks))

    def test_switch_successors(self):
        ir = self.ir("sw")
        sw = next(b for b in ir.blocks if ir.insns[b.pcs[-1]].op in ("tableswitch", "lookupswitch"))
        self.assertEqual(len(sw.succs), 4)  # three cases + default

    def test_ternary_merge(self):
        ir = self.ir("tern")
        ret = self.ops(ir, "areturn")[0]
        self.assertEqual(ret.stack_before[-1], cv.ref("java/util/AbstractList"))
        ir = self.ir("tern", cv.Coverage())
        self.assertEqual(self.ops(ir, "areturn")[0].stack_before[-1], cv.ref("java/lang/Object"))

    def test_handler_entry(self):
        ir = self.ir("tc")
        self.assertEqual(len(ir.handlers), 1)
        hb = ir.blocks[ir.handlers[0][2]]
        self.assertEqual(hb.entry_stack, (cv.ref("java/lang/NumberFormatException"),))
        self.assertIn(hb.id, ir.blocks[ir.block_of[0]].exc_succs)
        self.assertEqual(ir.insns[hb.pcs[0]].op, "astore")

    def test_new_init_pairing(self):
        ir = self.ir("nest")
        self.assertEqual(len(ir.new_pairs), 2)
        self.assertEqual({ir.new_class[p] for p in ir.new_pairs}, {"Fx$A", "Fx$B"})
        for newpc, inits in ir.new_pairs.items():
            self.assertEqual(len(inits), 1)
            self.assertGreater(inits[0], newpc)
            self.assertEqual(ir.insns[inits[0]].new_pc, newpc)
        # A's new comes first, its init last (B is constructed in between)
        a = next(p for p in ir.new_pairs if ir.new_class[p] == "Fx$A")
        b = next(p for p in ir.new_pairs if ir.new_class[p] == "Fx$B")
        self.assertLess(a, b)
        self.assertGreater(ir.new_pairs[a][0], ir.new_pairs[b][0])
        self.assertEqual(self.ops(ir, "areturn")[0].stack_before[-1], cv.ref("Fx$A"))

    def test_new_in_conditional_args(self):
        ir = self.ir("cond")
        (newpc, inits), = ir.new_pairs.items()
        self.assertEqual(ir.new_class[newpc], "Fx$A")
        self.assertEqual(len(inits), 1)
        init = ir.insns[inits[0]]
        self.assertEqual(len(init.constructed), 1)
        self.assertEqual(self.ops(ir, "areturn")[0].stack_before[-1], cv.ref("Fx$A"))
        # the conditional merges two params into Object
        merged = [i for i in self.ops(ir, "invokespecial") if i.operands[0] == "Fx$A"][0]
        self.assertEqual(merged.stack_before[-1], cv.ref("java/lang/Object"))

    def test_constructor_super_call(self):
        c = self.prog.classes["Fx"]
        ir = cv.analyze(self.prog, c, next(m for m in c.methods if m.name == "<init>"), COV)
        init = self.ops(ir, "invokespecial")[0]
        self.assertEqual(init.ctor_kind, "super")
        self.assertEqual(ir.params[0][1].kind, "uninitThis")

    def test_slot_reuse_two_variables(self):
        ir = self.ir("reuse")
        names = set(ir.var_kinds)
        self.assertIn("l0_i", names)
        self.assertIn("l0_r", names)

    def test_wide_and_narrow(self):
        ir = self.ir("wide")
        self.assertEqual([p[0] for p in ir.params], ["l0_j", "l2_d", "l4_i", "l5_r"])
        self.assertEqual(ir.var_decl["l4_i"], "Z")
        self.assertEqual(self.ops(ir, "baload")[0].decl, "B")
        self.assertEqual(self.ops(ir, "lstore")[0].defs, ["l6_j"])

    def test_load_store_names(self):
        ir = self.ir("loop")
        ld = self.ops(ir, "iload")[0]
        self.assertTrue(ld.uses[0].startswith("l") and ld.defs[0].startswith("s0_i"))

    def test_resolve_inherited_and_missing(self):
        res = cv.resolve(self.prog, COV)
        r = res.method("java/util/ArrayList", "stream", "()Ljava/util/stream/Stream;")
        self.assertIsInstance(r, cv.Library)
        self.assertEqual(r.entry["owner"], "java/util/Collection")
        self.assertEqual(r.entry["rust"], "jrt::coll_stream")
        m = res.method("java/lang/Integer", "parseInt", "(Ljava/lang/String;)I")
        self.assertIsInstance(m, cv.Missing)
        self.assertIsInstance(res.method("Fx$A", "<init>", "(Ljava/lang/Object;)V"), cv.InProgram)
        self.assertIsInstance(res.cls("Fx$A"), cv.InProgram)
        self.assertTrue(any("parseInt" in cv.key_str(k) for k, _ in res.missing()))

    def test_indy_resolution(self):
        res = cv.resolve(self.prog, COV)
        self.assertIsInstance(res.results[("indy", "java/lang/invoke/StringConcatFactory", "makeConcatWithConstants")],
                              cv.Library)
        self.assertIsInstance(res.results[("indy", "java/lang/invoke/LambdaMetafactory", "metafactory")], cv.Library)
        # the lambda's synthetic target resolves into the program
        lam = [r for k, r in res.results.items() if k[0] == "method" and k[2].startswith("lambda$lam")]
        self.assertTrue(lam and all(isinstance(r, cv.InProgram) for r in lam))

    def test_unsupported_bootstrap_missing(self):
        res = cv.Resolution()
        r = cv.Resolver(self.prog, COV)
        self.assertEqual(r.resolve_class("[I").entry["builtin"], "array")
        self.assertIsInstance(r.resolve_member("method", "[I", "clone", "()Ljava/lang/Object;"), cv.Library)
        self.assertIsInstance(r.resolve_member("method", "java/util/ArrayList", "hashCode", "()I"), cv.Missing)
        self.assertEqual(res.missing(), [])

    def test_all_methods_analyze(self):
        n = sum(1 for _ in cv.analyze_all(self.prog, COV))
        self.assertGreater(n, 10)

    def test_cli_check_exit_code(self):
        r = subprocess.run([sys.executable, os.path.join(os.path.dirname(FIX), "..", "..", "jport_convert.py"),
                            "--check", self.jar, "--mc", "0.0.0-none"], capture_output=True, text=True)
        # Exit 1 exactly when the installed coverage tables leave something unresolved.
        missing = cv.resolve(cv.load_program(self.jar, "0.0.0-none"), cv.load_coverage()).missing()
        self.assertEqual(r.returncode, 1 if missing else 0, r.stdout)
        self.assertIn("missing" if missing else "OK", r.stdout)


def _durability_jar():
    return next((j for root in jport_mappings.ROOTS
                 for j in glob.glob(f"{root}/instances/*/mods/durabilitytooltip-1.1.6-fabric-mc1.21.11.jar")), None)


@unittest.skipUnless(_durability_jar(), "Durability Tooltip jar not found")
class RealJarTests(unittest.TestCase):
    def test_analyze_every_method(self):
        prog = cv.load_program(_durability_jar(), "1.21.11")
        self.assertGreaterEqual(len(prog.classes), 5)
        n = 0
        for _c, _m, ir in cv.analyze_all(prog):
            n += 1
            self.assertTrue(ir.blocks[0].reachable)
        self.assertGreater(n, 10)


if __name__ == "__main__":
    unittest.main()
