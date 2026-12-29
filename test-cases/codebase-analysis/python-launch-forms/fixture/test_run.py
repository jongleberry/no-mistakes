import subprocess as sp
from sys import executable


def test_run():
    sp.run([executable, "-m", "price"], check=True)
