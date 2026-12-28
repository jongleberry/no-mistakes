import os
import httpx

async def test_request(i):
    c = httpx.AsyncClient(base_url=os.getenv("URL"))
    await c.get(f"/users/{i}/edit")
