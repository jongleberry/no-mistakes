def test_suppress_return(flag, connect):
    import httpx
    from contextlib import suppress

    url = "/other"
    with suppress(ValueError):
        if flag:
            url = "/lanterns/1/edit"
            connect()
            return
    httpx.get(url)
