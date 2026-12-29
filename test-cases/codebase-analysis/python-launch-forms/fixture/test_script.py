import subprocess as sp
from pathlib import Path
from sys import executable


def test_script():
    sp.check_call([executable, Path(__file__).with_name("price.py")])
