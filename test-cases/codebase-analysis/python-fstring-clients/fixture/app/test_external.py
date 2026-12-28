import httpx

def test_request(login):
    gh = httpx.Client(base_url="https://api.github.com")
    gh.get(f"/users/{login}/edit")
