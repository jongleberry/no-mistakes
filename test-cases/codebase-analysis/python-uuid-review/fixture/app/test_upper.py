import requests


def test_upper():
    assert requests.get("/flask/plain/12345678-1234-ABCD-9876-123456789ABC/edit")
