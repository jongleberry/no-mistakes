def test_for(items):
    import httpx

    url = helper()
    for item in items:
        url = "/users/1/edit"
    else:
        httpx.get(url)
