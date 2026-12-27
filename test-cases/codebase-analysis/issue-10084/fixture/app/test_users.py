import requests


def test_users():
    assert requests.get("/v1/users")
