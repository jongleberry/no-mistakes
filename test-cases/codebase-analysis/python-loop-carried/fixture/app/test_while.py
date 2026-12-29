def test_while(items):
    import httpx

    url = "/other"
    while items.pop():
        httpx.get(url)
        url = "/users/1/edit"
