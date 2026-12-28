import requests

def test_single(uid):
    requests.get("/users/%s/edit" % uid)
