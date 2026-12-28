import requests


def test_control():
    requests.get("/control")
    requests.get("/users/1/edit")
    requests.get("/other")
