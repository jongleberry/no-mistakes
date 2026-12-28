import requests

def test_positional(uid):
    requests.get("/users/{}/edit".format(uid))
