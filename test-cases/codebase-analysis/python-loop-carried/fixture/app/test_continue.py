def test_continue(items):
    import httpx

    url = "/other"
    for item in [1, 2]:
        httpx.get(url)
        if item == 1:
            url = "/users/1/edit"
            continue
        url = "/other"
