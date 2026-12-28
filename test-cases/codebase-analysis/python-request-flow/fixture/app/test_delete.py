import httpx
import requests


def test_send(value):
    client = httpx.Client()
    for _ in value:
        client.get("/users/1/edit")
        del client
        client = httpx.Client()


def test_control():
    requests.get("/control")
