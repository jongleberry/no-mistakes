import requests


def test_finally():
    url = "/users/1/edit"
    try:
        url = "/other"
    finally:
        requests.get(url)


def test_control():
    import requests

    requests.get("/control")
