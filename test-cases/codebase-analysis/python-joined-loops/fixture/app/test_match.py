def test_match(flag):
    import httpx

    url = "/other"
    match flag:
        case True:
            url = "/users/1/edit"
    httpx.get(url)
