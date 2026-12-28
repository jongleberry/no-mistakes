import httpx

def test_request(i):
    c = httpx.Client(base_url="http://localhost:8000")
    c.get(f"/users/{i}/edit")
