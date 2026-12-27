import requests

def test_dynamic(u):
    assert requests.get(f"/users/{u}/edit")
