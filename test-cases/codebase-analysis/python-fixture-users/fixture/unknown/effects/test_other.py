import os


def test_other():
    assert os.environ["REGION"] == "test"
