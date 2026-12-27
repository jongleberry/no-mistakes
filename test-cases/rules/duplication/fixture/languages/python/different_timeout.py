def publish(client, value):
    response = client.send(timeout=value)
    if response.failed:
        raise ValueError("failed")
    return response
