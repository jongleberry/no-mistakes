import requests
EDIT = "/users/{}/edit"

def test_module(uid):
    requests.get(EDIT.format(uid))
