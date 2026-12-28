import httpx
import requests


def test_send(value):
    client = httpx.Client()

    def send():
        client.get("/users/1/edit")

    for _ in value:
        client = httpx.Client()
    send()


def test_control():
    requests.get("/control")
