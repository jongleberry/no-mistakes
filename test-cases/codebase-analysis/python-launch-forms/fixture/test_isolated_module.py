import subprocess
import sys


def test_isolated_module():
    subprocess.run([sys.executable, "-I", "-m", "price"], check=False)
