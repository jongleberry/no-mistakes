def test_try():
    import httpx

    url = "/other"
    try:
        work()
        url = "/users/1/edit"
    except ValueError:
        url = "/other"
    else:
        httpx.get(url)
