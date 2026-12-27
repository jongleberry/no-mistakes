from pathlib import Path
from .helpers import open


def test_helper():
    assert open(Path(__file__).parent / "unused.txt")
