import requests


class TestUsers:
    URL = "/users/1/edit"

    def test_delete(self):
        self.URL = "/other"
        del self.URL
        requests.get(self.URL)


def test_control():
    import requests

    requests.get("/control")
