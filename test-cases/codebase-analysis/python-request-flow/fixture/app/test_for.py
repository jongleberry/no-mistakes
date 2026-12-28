import requests
import httpx


def test_send(value):
    for _ in range(3):
        client = httpx.Client()
    client.get("/users/1/edit")


def test_control():
    requests.get("/control")
