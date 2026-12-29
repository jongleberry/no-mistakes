def test_empty(items):
    import httpx

    url = "/users/1/edit"
    for item in []:
        httpx.get(url)
        url = "/other"
    httpx.get(url)
