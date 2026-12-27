def publish(client, value):
    response = client.send(delay=value)
    if response.failed:
        raise ValueError("failed")
    return response
