import requests

def test_request(port, uid):
    requests.get(f"http://[::1]:{port}/users/{uid}/edit")
