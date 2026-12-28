import requests


def test_send(value):
    try:
        run()
    except Error:
        url = "/users/1/edit"
    else:
        url = "/other"
    requests.get(url)


def test_control():
    requests.get("/control")
