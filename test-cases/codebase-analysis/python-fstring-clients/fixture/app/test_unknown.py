import requests

def test_unknown(base, path):
    session = requests.Session()
    session.get(f"{base}/{path}")
