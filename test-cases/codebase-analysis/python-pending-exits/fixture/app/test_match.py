def test_match(flag, connect):
    import httpx

    url = "/other"
    try:
        match flag:
            case True:
                url = "/lanterns/1/edit"
                connect()
                url = "/other"
                return
    except ValueError:
        httpx.get(url)
