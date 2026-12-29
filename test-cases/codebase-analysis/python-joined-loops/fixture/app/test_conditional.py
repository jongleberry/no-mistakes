def test_conditional(items):
    import httpx

    url = "/other"
    for item in items:
        if item:
            url = "/users/1/edit"
            break
    else:
        httpx.get(url)
