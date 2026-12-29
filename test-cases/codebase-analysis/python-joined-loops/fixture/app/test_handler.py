def test_handler():
    import httpx

    try:
        url = "/other"
    except ValueError:
        url = "/users/1/edit"
    else:
        httpx.get(url)
