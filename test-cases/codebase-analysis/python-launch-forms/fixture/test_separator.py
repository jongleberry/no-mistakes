import subprocess
import sys


def test_separator():
    subprocess.check_call([sys.executable, "-B", "--", "price.py"])
