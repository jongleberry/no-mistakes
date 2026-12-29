def test_known(items):
    import httpx

    url = "/other"
    for item in items:
        url = "/users/1/edit"
    else:
        httpx.get(url)
