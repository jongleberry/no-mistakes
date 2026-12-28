import httpx


def test_match(mode):
    c = httpx.Client(base_url="https://ext.example.com")
    match mode:
        case 1:
            c = httpx.Client(base_url="http://localhost")
    c.get("/users/1/edit")


def test_control():
    import requests

    requests.get("/control")
