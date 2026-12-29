def test_suppressed(flag):
    import httpx
    from contextlib import suppress

    url = "/other"
    with suppress(ValueError):
        if flag:
            url = "/lanterns/1/edit"
            raise ValueError
    httpx.get(url)
