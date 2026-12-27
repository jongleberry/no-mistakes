from pathlib import Path


def test_sibling():
    assert (Path(__file__).parent / "link.txt").resolve().with_name("sibling.txt").read_text()
