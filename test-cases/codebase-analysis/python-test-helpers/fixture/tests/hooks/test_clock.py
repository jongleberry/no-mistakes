import os


def test_clock():
    assert os.environ["NOW"] == "0"
