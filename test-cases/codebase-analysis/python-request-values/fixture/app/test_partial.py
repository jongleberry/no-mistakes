import requests

def test_partial(u):
    url = "/health"
    if u:
        url = opaque()
    requests.get(url)
