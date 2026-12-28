import requests


def test_inline():
    requests.get("/users/1/edit")


def test_control():
    import requests

    requests.get("/control")
