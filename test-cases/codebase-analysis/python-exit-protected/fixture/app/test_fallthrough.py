def test_fallthrough(flag):
    import httpx

    url = "/other"
    try:
        if flag:
            url = "/lanterns/1/edit"
            return
    finally:
        pass
    httpx.get(url)
