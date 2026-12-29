import subprocess
import sys


def test_cwd_script():
    subprocess.check_call([sys.executable, "-u", "shop/price.py"], cwd="service")
