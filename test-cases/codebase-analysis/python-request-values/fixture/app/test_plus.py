import requests

def test_plus(u):
    url = "/users/" + u + "/edit"
    requests.get(url)
