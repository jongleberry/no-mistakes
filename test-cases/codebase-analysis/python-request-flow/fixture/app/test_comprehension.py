import httpx
import requests


def test_send(value):
    client = httpx.Client()
    for group in value:
        items = [client for client in group]
    client.get("/users/1/edit")


def test_control():
    requests.get("/control")
