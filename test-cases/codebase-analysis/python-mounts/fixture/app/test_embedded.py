import requests


def test_embedded():
    assert requests.get("/file/12345678-1234-abcd-9876-123456789abc.json")
