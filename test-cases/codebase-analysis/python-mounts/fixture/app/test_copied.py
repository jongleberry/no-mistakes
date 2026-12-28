import requests


def test_copied():
    assert requests.get("/copy")
