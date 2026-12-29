def test_break(flag):
    import httpx

    url = "/other"
    for item in [1]:
        try:
            if flag:
                url = "/lanterns/1/edit"
                break
        finally:
            httpx.get(url)
