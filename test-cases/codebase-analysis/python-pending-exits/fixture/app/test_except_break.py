def test_except_break(flag, connect):
    import httpx

    url = "/other"
    try:
        for item in [1]:
            if flag:
                url = "/lanterns/1/edit"
                connect()
                break
    except ValueError:
        httpx.get(url)
