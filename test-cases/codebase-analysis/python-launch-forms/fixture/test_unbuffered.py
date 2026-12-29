import subprocess
import sys


def test_unbuffered():
    subprocess.check_call([sys.executable, "-u", "-m", "price"])
