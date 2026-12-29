def test_single(items):
    import httpx

    url = "/users/1/edit"
    for item in [1]:
        httpx.get(url)
        url = "/other"
