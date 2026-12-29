import subprocess
import sys


def test_xoption():
    subprocess.check_call([sys.executable, "-X", "dev", "-m", "price"])
