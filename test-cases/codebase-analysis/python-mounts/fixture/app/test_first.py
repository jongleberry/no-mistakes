import requests


def test_first():
    assert requests.get("/first")
