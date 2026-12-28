import requests

def test_right(uid):
    requests.get("/users/" + uid)
