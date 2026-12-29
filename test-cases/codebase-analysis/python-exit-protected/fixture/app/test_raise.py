def test_raise(flag):
    import httpx

    url = "/other"
    try:
        if flag:
            url = "/lanterns/1/edit"
            raise ValueError
    except ValueError:
        httpx.get(url)
