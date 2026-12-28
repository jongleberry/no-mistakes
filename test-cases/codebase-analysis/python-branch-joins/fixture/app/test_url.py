import requests


def test_url():
    try:
        url = "/users/1/edit"
    finally:
        pass
    requests.get(url)


def test_control():
    import requests

    requests.get("/control")
