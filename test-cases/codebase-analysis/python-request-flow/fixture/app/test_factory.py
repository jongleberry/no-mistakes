import requests


def test_send(value):
    from httpx import Client
    for _ in value:
        client = Client()
    client.get("/users/1/edit")


def test_control():
    requests.get("/control")
