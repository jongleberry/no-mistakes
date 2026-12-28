import requests
import httpx

def test_prefix(prefix):
    client = httpx.Client(base_url="https://external.example")
    client.get(prefix + "/users")
