def test_match(flag):
    import httpx

    match flag:
        case True:
            httpx = make_stub()
    client = httpx.Client(base_url="http://localhost")
    client.get("/users/1/edit")
