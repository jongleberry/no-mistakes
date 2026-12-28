import httpx


def test_with(manager, uid):
    c = httpx.Client(base_url="https://ext.example.com")
    with manager:
        c = make_client()
    c.get(f"/users/{uid}")
