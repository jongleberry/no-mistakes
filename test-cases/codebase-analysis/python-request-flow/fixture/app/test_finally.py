import requests


def test_send(value):
    url = "/other"
    try:
        url = "/users/1/edit"
    except Error:
        url = "/other"
    finally:
        requests.get(url)


def test_control():
    requests.get("/control")
