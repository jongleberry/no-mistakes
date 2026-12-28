def test_break_else(items):
    import httpx

    url = "/users/1/edit"
    for item in items:
        if item:
            url = "/other"
            break
    else:
        httpx.get(url)
