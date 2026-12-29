async def test_async(flag):
    import httpx

    if flag:
        httpx = make_stub()
    async with httpx.AsyncClient() as client:
        await client.get("/users/1/edit")
