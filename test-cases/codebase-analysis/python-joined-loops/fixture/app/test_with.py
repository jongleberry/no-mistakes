def test_with():
    import httpx

    url = "/other"
    with context():
        url = "/users/1/edit"
    httpx.get(url)
