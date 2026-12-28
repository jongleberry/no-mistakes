def test_nested_continue():
    import httpx

    url = "/other"
    for item in [1]:
        try:
            try:
                continue
            finally:
                url = "/lanterns/1/edit"
        finally:
            httpx.get(url)
