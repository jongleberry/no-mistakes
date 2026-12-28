import requests
import httpx


def test_send(value):
    client = httpx.Client()
    while value:
        client.get("/users/1/edit")
        client = httpx.Client()


def test_control():
    requests.get("/control")
