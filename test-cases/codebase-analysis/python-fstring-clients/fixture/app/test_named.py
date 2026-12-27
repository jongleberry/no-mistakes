import httpx

def test_request(i, url):
    c = httpx.Client(base_url=url)
    c.get(f"/users/{i}/edit")
