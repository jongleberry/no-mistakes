import requests

def test_map(u):
    requests.get("/users/{id}/edit".format_map(u))
