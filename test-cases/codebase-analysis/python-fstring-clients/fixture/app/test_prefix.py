import httpx

def test_request(i):
    c = httpx.Client(base_url="http://localhost:8000/api/v1")
    c.get(f"/items/{i}")
