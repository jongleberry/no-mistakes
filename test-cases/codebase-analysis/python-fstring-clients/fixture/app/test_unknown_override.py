import httpx

def test_request(base, uid):
    client = httpx.Client(base_url=base)
    client.get(f"http://localhost/users/{uid}/edit")
