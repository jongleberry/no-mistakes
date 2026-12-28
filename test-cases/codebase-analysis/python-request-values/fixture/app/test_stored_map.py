import requests

def test_stored_map(u):
    url = "/users/{id}/edit".format_map(u)
    requests.get(url)
