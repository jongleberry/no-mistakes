import requests

def test_opaque(u):
    url = "/health"
    url = opaque()
    requests.get(url)
