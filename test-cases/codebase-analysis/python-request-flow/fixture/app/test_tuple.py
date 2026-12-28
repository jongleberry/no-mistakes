import httpx
import requests


def test_send(value):
    client = httpx.Client()
    for pair in value:
        client.get("/users/1/edit")
        client, status = pair


def test_control():
    requests.get("/control")
