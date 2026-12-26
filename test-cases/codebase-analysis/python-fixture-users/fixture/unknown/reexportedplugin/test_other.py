import os


def test_other():
    assert os.environ["LC_ALL"] == "C"
