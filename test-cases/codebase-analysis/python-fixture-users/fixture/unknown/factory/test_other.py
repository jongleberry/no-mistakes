import os


def test_other():
    assert os.environ["ZONE"] == "UTC"
