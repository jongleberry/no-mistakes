import subprocess
import sys


def test_isolated():
    subprocess.check_call([sys.executable, "-I", "price.py"])
