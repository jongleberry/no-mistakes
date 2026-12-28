import requests

def test_percent(u):
    url = "/users/%s/edit" % u
    requests.get(url)
