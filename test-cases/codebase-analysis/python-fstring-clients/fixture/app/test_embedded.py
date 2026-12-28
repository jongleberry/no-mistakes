import requests

def test_version(version):
    requests.get(f"/v{version}/users")
    requests.get(f"https://other.example/v{version}/users")
