import requests

def test_left(base):
    requests.get(base + "/users/abc/edit")
