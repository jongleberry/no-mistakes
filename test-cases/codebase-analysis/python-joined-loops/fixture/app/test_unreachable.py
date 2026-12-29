def test_unreachable():
    import httpx

    while True:
        break
    else:
        httpx.Client().get("/users/1/edit")
