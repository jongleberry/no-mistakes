def test_while(items):
    import httpx

    url = helper()
    while items.pop():
        url = "/users/1/edit"
    else:
        httpx.get(url)
