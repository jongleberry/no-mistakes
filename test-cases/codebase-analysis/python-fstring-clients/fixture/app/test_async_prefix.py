import httpx

async def test_request(i):
    async with httpx.AsyncClient(base_url="http://127.0.0.1/api/v1/") as c:
        await c.get(f"items/{i}")
