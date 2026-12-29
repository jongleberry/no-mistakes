def test_nested(flag):
    import requests

    if flag:
        requests = make_stub()
    requests.sessions.Session().get("/users/1/edit")
