import json
from pathlib import Path

__file__: str
Path: type
open: object


def test_data():
    assert [Path for Path in ()] == []
    assert json.loads((Path(__file__).parent / "data.json").read_text())


def annotated_local():
    open: object
    return open(Path(__file__).parent / "unused.txt")
