import subprocess
import sys


def test_bytecode():
    subprocess.check_call([sys.executable, "-B", "-m", "price"])
