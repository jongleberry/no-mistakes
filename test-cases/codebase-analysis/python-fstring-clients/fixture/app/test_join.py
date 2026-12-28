import httpx
import requests

def test_different_clients(use_session, i):
    if use_session:
        c = requests.Session()
    else:
        c = httpx.Client(base_url="http://localhost:8000")
    c.get(f"/users/{i}/edit")

def test_one_arm(enabled, i):
    if enabled:
        client = requests.Session()
    client.get(f"/users/{i}/edit")

def test_later_arm(enabled, i):
    if enabled:
        client = {}
    else:
        client = httpx.Client(base_url="http://localhost:8000")
    client.get(f"/users/{i}/edit")

def test_different_bases(staging, i):
    if staging:
        c = httpx.Client(base_url="https://staging.example")
    else:
        c = httpx.Client(base_url="http://localhost:8000")
    c.get(f"/users/{i}/edit")
    c.get(f"https://other.example/users/{i}/edit")
