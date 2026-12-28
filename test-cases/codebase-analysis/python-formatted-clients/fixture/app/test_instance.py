import requests

class TestPaths:
    EDIT = "/users/{}/edit"

    def test_method(self, uid):
        requests.get(self.EDIT.format(uid))
