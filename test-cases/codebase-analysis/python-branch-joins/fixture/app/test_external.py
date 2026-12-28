import httpx


def test_external(mode):
    c = httpx.Client(base_url="https://ext.example.com")
    if mode:
        c = httpx.Client(base_url="https://other.example.com")
    c.get("/users/1/edit")


def test_control():
    import requests

    requests.get("/control")
