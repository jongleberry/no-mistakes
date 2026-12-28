import httpx


def test_if(local, uid):
    c = httpx.Client(base_url="https://ext.example.com")
    if local:
        c = make_client()
    c.get(f"/users/{uid}")
