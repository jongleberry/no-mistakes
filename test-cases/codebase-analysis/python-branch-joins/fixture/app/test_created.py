import httpx


def test_created():
    try:
        c = httpx.Client(base_url="http://localhost")
    finally:
        pass
    c.get("/users/1/edit")


def test_control():
    import requests

    requests.get("/control")
