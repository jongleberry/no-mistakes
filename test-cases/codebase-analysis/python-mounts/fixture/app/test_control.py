import requests


def test_control():
    assert requests.get("/ids/12345678-1234-ABCD-9876-123456789ABC")
