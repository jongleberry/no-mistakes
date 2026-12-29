def test_after_break():
    import httpx

    url = "/other"
    for item in [1]:
        try:
            break
        finally:
            url = "/lanterns/1/edit"
    httpx.get(url)
