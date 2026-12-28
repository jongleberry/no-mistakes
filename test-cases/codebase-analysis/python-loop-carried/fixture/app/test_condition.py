def test_condition(items):
    import httpx

    url = "/other"
    while httpx.get(url).ok:
        url = "/users/1/edit"
