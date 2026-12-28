import requests
import httpx


async def test_send(value):
    async for item in value:
        client = httpx.Client()
    client.get("/users/1/edit")


def test_control():
    requests.get("/control")
