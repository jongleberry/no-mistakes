import subprocess
import sys


def test_hash():
    subprocess.check_call([sys.executable, "--check-hash-based-pycs", "always", "-m", "price"])
