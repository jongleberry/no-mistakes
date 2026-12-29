import subprocess
import sys


def test_cwd():
    subprocess.check_call([sys.executable, "-m", "shop.price"], cwd="service")
