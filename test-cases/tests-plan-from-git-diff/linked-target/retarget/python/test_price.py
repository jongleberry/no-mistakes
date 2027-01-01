from pathlib import Path


def test_price():
    assert (Path(__file__).parent / "alias" / "price.txt").read_text().strip() == "42"
