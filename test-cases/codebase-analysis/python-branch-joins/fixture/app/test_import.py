def test_import():
    try:
        import httpx
    finally:
        pass
    c = httpx.Client(base_url="http://localhost")
    c.get("/users/1/edit")


def test_control():
    import requests

    requests.get("/control")
