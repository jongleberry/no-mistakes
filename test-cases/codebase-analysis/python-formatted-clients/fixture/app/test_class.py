import requests

class Paths:
    EDIT = "/users/%s/edit"

def test_class(uid):
    requests.get(Paths.EDIT % uid)
