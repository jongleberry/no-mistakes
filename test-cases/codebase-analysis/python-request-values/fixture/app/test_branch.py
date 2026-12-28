import requests

def test_branch(u):
    url = "/health"
    if u:
        url = "/users/1/edit"
    requests.get(url)
