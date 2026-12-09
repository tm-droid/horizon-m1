"""JVM-vs-Rust: compile each tests/fixtures/convert/*.java (that has a Main-Class), run on the JVM and as a converted
--plain crate, compare stdout. Needs the temurin JDK and the pinned cargo; skipped otherwise."""
import glob
import os
import subprocess
import sys
import tempfile
import unittest

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, os.path.dirname(HERE))
import jport_convert  # noqa: E402

JDK = "/Library/Java/JavaVirtualMachines/temurin-25.jdk/Contents/Home/bin"
LH = os.path.expanduser("~/Library/Application Support/horizon-launcher")
LOCK = "/private/tmp/claude-503/s/643587511582/scratchpad/heavy.lock"
FIX = os.path.join(HERE, "fixtures", "convert", "emit")
READY = os.path.isdir(JDK) and os.path.isdir(os.path.join(LH, "rust", "1.99.1-aarch64-apple-darwin"))


@unittest.skipUnless(READY, "needs temurin JDK and the launcher's pinned rust")
class EmitTests(unittest.TestCase):
    def check(self, name):
        with tempfile.TemporaryDirectory() as t:
            cls = os.path.join(t, "c")
            os.makedirs(cls)
            subprocess.run([JDK + "/javac", "--release", "21", "-d", cls, os.path.join(FIX, name + ".java")], check=True)
            mf = os.path.join(t, "m.txt")
            open(mf, "w").write("Main-Class: %s\n" % name)
            jar = os.path.join(t, "a.jar")
            subprocess.run([JDK + "/jar", "cfm", jar, mf, "-C", cls, "."], check=True)
            jv = subprocess.run([JDK + "/java", "-cp", cls, name], capture_output=True, text=True)
            out = os.path.join(t, "crate_" + name.lower())
            self.assertEqual(jport_convert.main([jar, "--plain", "--out", out]), 0)
            env = dict(os.environ, CARGO_HOME=LH + "/cargo", CARGO_TARGET_DIR=LH + "/native/target-jport.noindex/target-conv",
                       PATH=LH + "/rust/1.99.1-aarch64-apple-darwin/bin:" + os.environ["PATH"])
            r = subprocess.run(["/usr/bin/lockf", "-k", LOCK, "cargo", "run", "--offline", "-q"], cwd=out, env=env,
                               capture_output=True, text=True)
            self.assertEqual(r.stdout, jv.stdout, r.stderr[-1500:])
            self.assertEqual(r.returncode, jv.returncode, r.stderr[-1500:])

    def test_arith(self):
        self.check("Arith")

    def test_objects(self):
        self.check("Objects")

    def test_exceptions(self):
        self.check("Exceptions")

    def test_enums(self):
        self.check("Enums")

    def test_lambdas(self):
        self.check("Lambdas")

    def test_uncaught(self):
        self.check("Uncaught")

    def test_switches(self):
        self.check("Switches")


if __name__ == "__main__":
    unittest.main()
