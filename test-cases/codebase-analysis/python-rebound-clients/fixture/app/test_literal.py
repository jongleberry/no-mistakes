import httpx


def test_literal(local):
    c = httpx.Client(base_url="https://ext.example.com")
    if local:
        c = make_client()
    c.get("/users/1")
