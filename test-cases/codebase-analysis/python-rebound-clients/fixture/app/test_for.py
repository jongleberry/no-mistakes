import httpx


def test_for(items, uid):
    c = httpx.Client(base_url="http://localhost")
    for item in items:
        c = httpx.Client(base_url="https://ext.example.com")
    c.get(f"/users/{uid}")
