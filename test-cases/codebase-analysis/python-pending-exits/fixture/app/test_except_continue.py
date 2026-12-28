def test_except_continue(flag, connect):
    import httpx

    url = "/other"
    try:
        for item in [1]:
            if flag:
                url = "/lanterns/1/edit"
                connect()
                continue
    except ValueError:
        httpx.get(url)
