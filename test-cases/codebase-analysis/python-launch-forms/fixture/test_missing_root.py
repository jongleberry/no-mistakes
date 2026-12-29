import subprocess
import sys


def test_missing_root():
    subprocess.run([sys.executable, "-m", "shop.price"], check=False)
