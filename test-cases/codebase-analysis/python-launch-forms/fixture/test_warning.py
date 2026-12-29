import subprocess
import sys


def test_warning():
    subprocess.check_call([sys.executable, "-W", "ignore", "-m", "price"])
