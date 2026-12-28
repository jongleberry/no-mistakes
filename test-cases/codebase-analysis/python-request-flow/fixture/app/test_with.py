import httpx
import requests


def test_send(value):
    for _ in value:
        with httpx.Client() as client:
            run()
    client.get("/users/1/edit")


def test_control():
    requests.get("/control")
