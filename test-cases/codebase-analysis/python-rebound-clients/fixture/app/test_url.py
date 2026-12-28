import requests


def test_url(local):
    url = "/users/1"
    if not local:
        url = make_url()
    requests.get(url)
