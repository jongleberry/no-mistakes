async def test_async(items):
    import httpx

    url = helper()
    async for item in items:
        url = "/users/1/edit"
    else:
        httpx.get(url)
