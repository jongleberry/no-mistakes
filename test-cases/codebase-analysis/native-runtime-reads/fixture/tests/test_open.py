import os
from pathlib import Path


def test_open():
    with open(os.path.join(os.path.dirname(__file__), "other.txt")) as stream:
        assert stream.read()
    assert (Path(__file__).resolve().parent / "raw.txt").read_bytes()
    name = "unused.txt"
    assert (Path(__file__).parent / name).read_text()
