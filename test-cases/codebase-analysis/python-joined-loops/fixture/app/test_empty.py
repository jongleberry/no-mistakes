def test_empty():
    import httpx

    url = "/other"
    for item in []:
        url = "/users/1/edit"
    else:
        httpx.get(url)
