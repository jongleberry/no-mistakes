def test_handler(flag):
    import httpx

    url = "/other"
    try:
        raise ValueError
    except ValueError:
        if flag:
            url = "/lanterns/1/edit"
            return
    finally:
        httpx.get(url)
