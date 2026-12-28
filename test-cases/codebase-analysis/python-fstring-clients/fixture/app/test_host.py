import requests

def test_request(host, i):
    requests.get(f"http://{host}:8000/users/{i}/edit")
