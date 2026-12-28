import requests


def test_private():
    assert requests.get("/private/users")
