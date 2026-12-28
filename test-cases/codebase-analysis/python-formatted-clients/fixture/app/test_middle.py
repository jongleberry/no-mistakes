import requests

def test_middle(uid):
    requests.get("/users/" + uid + "/edit")
