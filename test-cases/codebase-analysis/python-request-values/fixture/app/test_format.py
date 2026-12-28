import requests

def test_format(u):
    url = "/users/{}/edit".format(u)
    requests.get(url)
