import requests


def test_send(value):
    from app import constants
    url = constants.EDIT
    requests.get(url)


def test_control():
    requests.get("/control")
