import httpx


def test_except():
    c = httpx.Client(base_url="https://ext.example.com")
    try:
        c = httpx.Client(base_url="http://localhost")
    except ValueError:
        pass
    c.get("/users/1/edit")


def test_control():
    import requests

    requests.get("/control")
