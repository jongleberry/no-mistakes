def test_after(items):
    import httpx

    url = "/users"
    part = "/1"
    for item in [1, 2]:
        url += part
    httpx.get(url)
