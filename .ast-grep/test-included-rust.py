"""Exercise the installed parser and formatter against a saved checkout."""
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile
import unittest

SCRIPT = Path(__file__).resolve().with_name("check-included-rust.py")
FIXTURE = SCRIPT.parents[1] / "fixtures/included-rust"


class IncludedRust(unittest.TestCase):
    def setUp(self):
        temp = tempfile.TemporaryDirectory()
        self.addCleanup(temp.cleanup)
        self.root = Path(temp.name)
        shutil.copytree(FIXTURE, self.root, dirs_exist_ok=True)
        shutil.copytree(FIXTURE / "fixtures", self.root / "test-cases")
        self.baseline = self.root / ".ast-grep/included-rust-baseline.txt"
        self.baseline.parent.mkdir()
        self.baseline.touch()

    def invoke(self, *args, status=0):
        run = subprocess.run([sys.executable, SCRIPT, *args], cwd=self.root,
                             capture_output=True, text=True)
        self.assertEqual(run.returncode, status, run.stdout + run.stderr)
        return run.stdout + run.stderr

    def test_check_and_format(self):
        report = self.invoke(status=1)
        self.assertIn("Needs rustfmt: items.rs", report)
        self.assertIn("Not checked (fragment): values.rs", report)
        self.assertIn("2 includes, 1 not checked, 1 need formatting", report)
        self.baseline.write_text("items.rs\n")
        self.invoke()
        self.invoke("--write")
        self.assertEqual(self.baseline.read_text(), "")
        self.assertIn("0 need formatting", self.invoke())
        self.assertEqual((self.root / "fixtures/ignored.rs").read_bytes(),
                         (FIXTURE / "fixtures/ignored.rs").read_bytes())
        self.baseline.write_text("items.rs\n")
        self.assertIn("Remove from", self.invoke(status=1))

    def test_empty_baseline_cannot_grow(self):
        def git(*args):
            subprocess.run(["git", *args], cwd=self.root, check=True, capture_output=True)
        git("init", "--template=")
        git("add", ".")
        git("-c", "user.name=Test", "-c", "user.email=test@example.org",
            "commit", "-m", "Empty baseline")
        self.baseline.write_text("items.rs\n")
        self.assertIn("New baseline entries", self.invoke("--base", "HEAD", status=1))


if __name__ == "__main__":
    unittest.main()
