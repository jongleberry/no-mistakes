from contextlib import suppress

import requests


def test_send():
    url = "/users/1/edit"
    with suppress(ValueError):
        run()
        url = "/other"
    requests.get(url)


def test_control():
    requests.get("/control")
