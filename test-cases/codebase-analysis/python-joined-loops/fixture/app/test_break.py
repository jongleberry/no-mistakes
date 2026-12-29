def test_break(items):
    import httpx

    url = "/other"
    for item in items:
        url = "/users/1/edit"
        break
    else:
        httpx.get(url)
