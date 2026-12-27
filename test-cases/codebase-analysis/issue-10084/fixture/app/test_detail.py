import requests


def test_detail():
    assert requests.get("/item/42.json")
