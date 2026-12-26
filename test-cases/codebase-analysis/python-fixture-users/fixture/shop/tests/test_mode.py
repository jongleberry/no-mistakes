import os


def test_mode():
    assert os.environ.get("MODE", "test") == "test"
