import requests

def test_loop(u):
    url = "/health"
    for item in u:
        url = "/users/1/edit"
    requests.get(url)
