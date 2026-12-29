def test_return(flag):
    import httpx

    url = "/other"
    try:
        if flag:
            url = "/lanterns/1/edit"
            return
    finally:
        httpx.get(url)
