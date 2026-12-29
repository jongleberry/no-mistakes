from subprocess import Popen
from sys import executable


def test_popen():
    with Popen(args=(executable, "-m", "price")) as child:
        assert child.wait() == 0
