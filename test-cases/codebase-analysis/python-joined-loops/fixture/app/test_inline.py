def test_inline():
    import httpx

    httpx.Client(base_url="http://localhost").get("/users/1/edit")
