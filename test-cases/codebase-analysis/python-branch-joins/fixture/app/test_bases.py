import httpx


def test_bases(mode):
    client = httpx.Client(base_url="https://ext.example.com")
    if mode == 1:
        client = httpx.Client(base_url="http://localhost/users/1")
    elif mode == 2:
        client = httpx.Client(base_url="http://localhost/other")
    alias = client
    alias.get("/edit")


def test_control():
    import requests

    requests.get("/control")
