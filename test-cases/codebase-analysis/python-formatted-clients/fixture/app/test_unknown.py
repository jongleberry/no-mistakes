import requests

def test_unknown(pattern, uid):
    requests.get(pattern.format(uid))
