import httpx

def test_request(port, uid):
    with httpx.Client(base_url=f"http://localhost:{port}/api/v1") as client:
        client.get(f"/items/{uid}")
