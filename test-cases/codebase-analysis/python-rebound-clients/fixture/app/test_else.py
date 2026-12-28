import httpx


def test_else(local, uid):
    c = httpx.Client(base_url="https://ext.example.com")
    if local:
        pass
    else:
        c = make_client()
    c.get(f"/users/{uid}")
