def test_session(flag):
    import requests

    if flag:
        requests = make_stub()
    with requests.Session() as client:
        client.get("/users/1/edit")
