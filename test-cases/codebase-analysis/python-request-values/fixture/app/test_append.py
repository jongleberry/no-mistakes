import requests

def test_append(u):
    url = "/users/"
    url += u
    url += "/edit"
    requests.get(url)
