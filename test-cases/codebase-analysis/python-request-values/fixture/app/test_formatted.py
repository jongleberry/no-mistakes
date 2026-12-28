import requests

def test_formatted(u):
    url = f"/users/{u}/edit"
    requests.get(url)
