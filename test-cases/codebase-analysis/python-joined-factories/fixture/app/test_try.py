def test_try():
    import httpx

    try:
        work()
    except Exception:
        httpx = make_stub()
    else:
        work()
    client = httpx.Client(base_url="http://localhost")
    client.get("/users/1/edit")
