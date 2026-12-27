import requests

def test_partial(uid):
    requests.get("/users/curr{}/edit".format(uid))
