import requests


def test_control():
    assert requests.get("/other")
    assert requests.get("/files")
    assert requests.get("/item/42.xml")
    assert requests.get("/item/abc.json")
    assert requests.get("/not-a-route")
    assert requests.get("/private")
