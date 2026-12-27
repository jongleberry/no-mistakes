from pathlib import Path


def test_resolved():
    assert ((Path(__file__).parent / "link.txt").resolve().parent / "linked.txt").read_text()
