import requests


def test_send(value):
    match value:
        case 1:
            url = "/users/1/edit"
        case _:
            url = "/other"
    requests.get(url)


def test_control():
    requests.get("/control")
