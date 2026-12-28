import requests

def test_missing(flag):
    if flag:
        url = "/health"
    requests.get(url)
