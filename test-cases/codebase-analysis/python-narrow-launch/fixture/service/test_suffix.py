import subprocess
import sys


def test_suffix():
    subprocess.run([sys.executable, "shop/price.py"], cwd="wrong")
