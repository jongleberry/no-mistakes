import requests


def test_dynamic():
    assert requests.get("/dynamic")
