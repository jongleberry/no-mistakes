import requests


class TestClient:
    URL = "/users/1/edit"

    def test_send(self):
        url = self.URL
        requests.get(url)


def test_control():
    requests.get("/control")
