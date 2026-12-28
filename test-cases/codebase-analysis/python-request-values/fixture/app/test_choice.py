import requests

def test_choice(flag):
    url = "/health" if flag else "/users/1/edit"
    requests.get(url)
