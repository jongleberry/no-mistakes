import requests

def test_tuple(uid, query):
    requests.get("/users/%s/edit?q=%s" % (uid, query))
