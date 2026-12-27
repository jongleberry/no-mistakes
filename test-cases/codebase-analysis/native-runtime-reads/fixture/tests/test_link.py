from pathlib import Path


def test_link():
    assert Path(__file__).with_name("link.txt").read_text()
