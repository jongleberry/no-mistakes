import httpx


def test_prefix(context):
    c = httpx.Client(base_url="http://localhost")
    with context():
        c = httpx.Client(base_url="https://ext.example.com")
    c.get("/users/1/edit")


def test_control():
    import requests

    requests.get("/control")
