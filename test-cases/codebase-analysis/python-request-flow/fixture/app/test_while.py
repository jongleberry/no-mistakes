import requests
import httpx


def test_send(value):
    while value:
        client = httpx.Client()
    client.get("/users/1/edit")


def test_control():
    requests.get("/control")
