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


def conditional_reader(flag):
    from pathlib import Path

    if flag:
        Path = object
    elif flag is None:
        Path = str
    else:
        return (Path(__file__).parent / "branch.txt").read_text()
    return Path(__file__).with_name("unused.txt").read_text()
