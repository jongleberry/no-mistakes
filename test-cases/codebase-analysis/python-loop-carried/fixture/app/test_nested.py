def test_nested(items):
    import httpx

    url = "/other"
    for item in items:
        for entry in [1]:
            httpx.get(url)
            url = "/users/1/edit"
            break
