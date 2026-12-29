def test_early(items):
    import httpx

    url = "/other"
    for item in items:
        if item:
            break
        url = "/users/1/edit"
    else:
        httpx.get(url)
