import requests

def test_plain(u):
    url = "/users/1/edit"
    requests.get(url)
