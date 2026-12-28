import requests

def test_numbered(uid):
    requests.get("/users/{0}/edit".format(uid))
