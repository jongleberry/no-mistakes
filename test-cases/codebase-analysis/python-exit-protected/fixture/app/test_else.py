def test_else(flag):
    import httpx

    url = "/other"
    try:
        int("1")
    except ValueError:
        pass
    else:
        if flag:
            url = "/lanterns/1/edit"
            return
    finally:
        httpx.get(url)
