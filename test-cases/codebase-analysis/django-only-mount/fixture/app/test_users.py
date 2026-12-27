import requests


def test_users():
    assert requests.get("/users")
