import requests


def test_resources():
    assert requests.get("/orders")
