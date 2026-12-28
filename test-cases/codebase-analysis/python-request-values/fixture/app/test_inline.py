import requests

def test_inline(u):
    requests.get(f"/users/{u}/edit")
