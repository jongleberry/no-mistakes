import httpx

def test_same_base(authenticated, credentials, i):
    if authenticated:
        c = httpx.Client(base_url="http://localhost/api/v1", auth=credentials)
    else:
        c = httpx.Client(base_url="http://localhost/api/v1")
    c.get(f"/items/{i}")
