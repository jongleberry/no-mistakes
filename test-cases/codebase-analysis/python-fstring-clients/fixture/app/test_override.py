import httpx

def test_request(i):
    c = httpx.Client(base_url="https://api.github.com")
    c.get(f"http://localhost/users/{i}/edit")
