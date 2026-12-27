import requests


def test_api():
    assert requests.patch("/items/1")
