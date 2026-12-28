import httpx

async def test_request(i):
    c: httpx.AsyncClient = httpx.AsyncClient(base_url="https://api.github.com")
    await c.get(f"/users/{i}/edit")
