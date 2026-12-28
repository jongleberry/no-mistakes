import httpx


def test_with():
    with httpx.Client(base_url="http://localhost") as c:
        c.get("/users/1/edit")


def test_control():
    import requests

    requests.get("/control")
