def test_break(items):
    import httpx

    url = "/other"
    while True:
        if items.pop():
            break
        url = "/users/1/edit"
    httpx.get(url)
