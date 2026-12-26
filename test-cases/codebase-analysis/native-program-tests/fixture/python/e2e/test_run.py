import subprocess
import sys


def test_run():
    output = subprocess.check_output([sys.executable, "-m", "greet"], text=True)
    assert output == "hello\n"
