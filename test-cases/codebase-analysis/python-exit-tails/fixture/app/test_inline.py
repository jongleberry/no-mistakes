def test_inline():
    import httpx

    httpx.Client(base_url="http://localhost").get("/lanterns/1/edit")
