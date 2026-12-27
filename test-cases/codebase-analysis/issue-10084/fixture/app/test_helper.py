import requests


def test_helper():
    assert requests.get("/added")
