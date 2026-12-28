def test_with():
    import httpx

    with context():
        work()
        httpx = make_stub()
    client = httpx.Client(base_url="http://localhost")
    client.get("/users/1/edit")
