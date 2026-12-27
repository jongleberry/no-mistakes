import requests


def test_second():
    assert requests.get("/second")
