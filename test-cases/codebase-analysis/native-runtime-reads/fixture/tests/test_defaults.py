from pathlib import Path


def reader(Path=Path, content=(Path(__file__).parent / "data.json").read_text()):
    return content


try:
    raise ValueError()
except ValueError as open:
    pass


def test_after():
    with open(Path(__file__).parent / "other.txt") as stream:
        assert stream.read()
