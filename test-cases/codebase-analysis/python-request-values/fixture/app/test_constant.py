import requests
URL = "/health"

def test_constant(u):
    requests.get(URL)
