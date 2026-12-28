import httpx

def test_host(host):
    client = httpx.Client(base_url="https://external.example/api")
    client.get("http://{}/users/current/edit".format(host))
