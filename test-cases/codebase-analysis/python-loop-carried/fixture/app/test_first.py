def test_first(items):
    import httpx

    url = "/users/1/edit"
    while True:
        httpx.get(url)
        url = "/other"
        if items.pop():
            break
