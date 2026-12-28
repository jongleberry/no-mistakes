def test_request(client, i):
    client.get(f"/users/{i}/edit")
