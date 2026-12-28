import httpx


def test_none(local, uid):
    c = httpx.Client(base_url="https://ext.example.com")
    if local:
        c = None
    c.get(f"/users/{uid}")
