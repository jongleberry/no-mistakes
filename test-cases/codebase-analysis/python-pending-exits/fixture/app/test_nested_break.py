def test_nested_break():
    import httpx

    url = "/other"
    for item in [1]:
        try:
            try:
                break
            finally:
                url = "/lanterns/1/edit"
        finally:
            httpx.get(url)
