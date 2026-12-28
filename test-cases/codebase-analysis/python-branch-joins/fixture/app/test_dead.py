import requests


def test_dead():
    url = "/users/1/edit"
    try:
        url = "/other"
    finally:
        pass
    requests.get(url)


def test_control():
    import requests

    requests.get("/control")
