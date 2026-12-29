def test_for(items):
    import httpx

    url = "/other"
    for item in items:
        httpx.get(url)
        url = "/users/1/edit"
