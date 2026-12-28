def test_except_return(flag, connect):
    import httpx

    url = "/other"
    try:
        if flag:
            url = "/lanterns/1/edit"
            connect()
            return
    except ValueError:
        httpx.get(url)
