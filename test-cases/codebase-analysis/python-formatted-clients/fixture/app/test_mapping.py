import requests

def test_mapping(uid):
    requests.get("/users/%(id)s/edit" % {"id": uid})
