import requests


def test_send(value):
    url = "/users/1/edit"
    match value:
        case 1:
            url = "/other"
    requests.get(url)


def test_control():
    requests.get("/control")
