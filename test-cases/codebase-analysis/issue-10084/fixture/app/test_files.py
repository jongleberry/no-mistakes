import requests


def test_files():
    assert requests.get("/files/a/b")
    assert requests.get("/archive/a/b/raw")
