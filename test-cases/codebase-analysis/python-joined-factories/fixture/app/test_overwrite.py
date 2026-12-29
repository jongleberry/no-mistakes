def test_overwrite(flag):
    import httpx

    if flag:
        httpx = make_stub()
    httpx = make_stub()
    client = httpx.Client(base_url="http://localhost")
    client.get("/users/1/edit")
