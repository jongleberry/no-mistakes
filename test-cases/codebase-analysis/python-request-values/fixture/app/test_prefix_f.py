import requests
import httpx

def test_prefix_f(prefix):
    client = httpx.Client(base_url="https://external.example")
    client.get(f"{prefix}/users")
