import requests


def test_factory():
    assert requests.get("/users")
