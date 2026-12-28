def test_else(items):
    import httpx

    url = "/users"
    part = "/1"
    for item in [1, 2]:
        url += part
    else:
        httpx.get(url)
