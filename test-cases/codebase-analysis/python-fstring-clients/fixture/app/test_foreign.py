import httpx

def test_request(i):
    c = httpx.Client(base_url="http://localhost/api/v1")
    c.get(f"https://api.github.com/users/{i}/edit")
