import requests


def test_send(value):
    url = "/users/1/edit"
    try:
        run()
        url = "/other"
    except Error:
        requests.get(url)


def test_control():
    requests.get("/control")
