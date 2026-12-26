import os


def test_other():
    assert os.environ["TEST_NAME"] == "test_other"
