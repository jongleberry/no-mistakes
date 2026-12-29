def test_continue(flag):
    import httpx

    url = "/other"
    for item in [1]:
        try:
            if flag:
                url = "/lanterns/1/edit"
                continue
        finally:
            httpx.get(url)
