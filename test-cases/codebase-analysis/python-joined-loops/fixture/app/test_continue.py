def test_continue(items):
    import httpx

    url = "/other"
    for item in items:
        if item:
            url = "/users/1/edit"
            continue
        url = "/other"
    else:
        httpx.get(url)
