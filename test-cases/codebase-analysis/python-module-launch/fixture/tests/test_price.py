import subprocess
import sys


def test_price():
    assert int(subprocess.check_output([sys.executable, "-m", "shop.price"])) == 1
