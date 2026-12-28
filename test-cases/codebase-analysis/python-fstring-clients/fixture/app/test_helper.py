def make():
    return get_client()

def test_request(i):
    make().get(f"/users/{i}/edit")
