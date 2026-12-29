def test_replaced(flag):
    import httpx

    if flag:
        httpx = make_stub()
    else:
        httpx = other_stub()
    client = httpx.Client(base_url="http://localhost")
    client.get("/users/1/edit")
