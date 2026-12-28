def test_module(local, uid):
    if local:
        import requests as c
    else:
        c = make_client()
    c.get(f"/users/{uid}")
