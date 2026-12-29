import subprocess
import sys


def test_literal():
    subprocess.check_call([sys.executable, "price.py"])
