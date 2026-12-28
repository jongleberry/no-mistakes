def test_unverified(client, base, path, host, i):
    client.get("/users/123/edit")
    client.get(f"{base}/{path}")
    client.get(f"http://{host}/users/{i}/edit")
    client.get(f"/users/{i}/edit")
