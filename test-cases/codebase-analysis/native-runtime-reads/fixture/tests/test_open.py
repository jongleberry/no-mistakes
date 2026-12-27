import os
from pathlib import Path


def test_open():
    with open(os.path.join(os.path.dirname(__file__), "other.txt")) as stream:
        assert stream.read()
    assert (Path(__file__).resolve().parent / "raw.txt").read_bytes()
    name = "unused.txt"
    assert (Path(__file__).parent / name).read_text()


def shadowed(Path):
    return (Path(__file__).parent / "unused.txt").read_text()


def only_write():
    with open(Path(__file__).parent / "unused.txt", "w") as stream:
        stream.write("example")


def test_join():
    with open(Path(__file__).parent.joinpath("other.txt"), mode="rb") as stream:
        assert stream.read()


def test_with_name():
    identity = lambda Path: Path
    assert identity(Path)(__file__)
    assert Path(__file__).with_name("other.txt").read_text()


def custom_reader():
    def open(path):
        return path

    return open(Path(__file__).parent / "unused.txt")


def captured_reader(data):
    match data:
        case {"reader": open} if open(Path(__file__).parent / "unused.txt"):
            return open(Path(__file__).parent / "unused.txt")


def exception_reader():
    try:
        raise ValueError()
    except ValueError as open:
        return open(Path(__file__).parent / "unused.txt")
