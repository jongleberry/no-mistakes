import subprocess as sp
from sys import executable


def test_dynamic():
    name = "price"
    sp.call([executable, "-m", name])
