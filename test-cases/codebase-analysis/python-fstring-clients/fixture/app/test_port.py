import requests

def test_request(port, uid):
    requests.get(f"http://localhost:{port}/users/{uid}/edit")
