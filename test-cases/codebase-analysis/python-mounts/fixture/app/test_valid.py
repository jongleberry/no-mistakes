import requests


def test_valid():
    assert requests.get("/ids/12345678-1234-abcd-9876-123456789abc")
