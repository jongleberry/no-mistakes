def test_nonempty():
    import httpx

    url = "/users/1/edit"
    for item in [1]:
        url = "/other"
    else:
        httpx.get(url)
