import httpx


def test_while(items, uid):
    c = httpx.Client(base_url="http://localhost")
    while items.pop():
        c = httpx.Client(base_url="https://ext.example.com")
    c.get(f"/users/{uid}")
