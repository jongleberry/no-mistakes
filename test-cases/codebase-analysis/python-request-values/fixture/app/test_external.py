import requests

def test_external(u):
    url = "https://external.example/health"
    requests.get(url)
