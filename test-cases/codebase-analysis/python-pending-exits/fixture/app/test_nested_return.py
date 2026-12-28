def test_nested_return():
    import httpx

    url = "/other"
    try:
        try:
            return
        finally:
            url = "/lanterns/1/edit"
    finally:
        httpx.get(url)
