import requests


def test_public():
    assert requests.get("/public/users")
