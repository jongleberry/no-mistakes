def test_nested_raise():
    import httpx

    url = "/other"
    try:
        try:
            raise ValueError
        finally:
            url = "/lanterns/1/edit"
    finally:
        httpx.get(url)
