import httpx

def test_request(port, uid):
    httpx.get(f"http://127.0.0.1:{port}/users/{uid}/edit")
