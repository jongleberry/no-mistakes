def test_cleanup_loop(flag):
    import httpx

    url = "/other"
    try:
        if flag:
            url = "/lanterns/1/edit"
            return
    finally:
        for item in [1]:
            try:
                if flag:
                    continue
                break
            finally:
                pass
        else:
            httpx.get(url)
