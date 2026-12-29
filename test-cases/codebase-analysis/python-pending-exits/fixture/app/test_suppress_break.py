def test_suppress_break(flag, connect):
    import httpx
    from contextlib import suppress

    url = "/other"
    with suppress(ValueError):
        for item in [1]:
            if flag:
                url = "/lanterns/1/edit"
                connect()
                break
    httpx.get(url)
