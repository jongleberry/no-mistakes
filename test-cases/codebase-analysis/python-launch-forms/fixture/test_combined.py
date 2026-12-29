import subprocess
import sys


def test_combined():
    subprocess.check_call([sys.executable, "-Bu", "-Xdev", "-Wignore", "-mprice"])
