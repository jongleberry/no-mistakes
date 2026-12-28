import requests

def test_named(uid):
    requests.get("/users/{id}/edit".format(id=uid))
