import requests

class TestOverride:
    EDIT = "/users/{}/edit"

    def test_external(self, uid):
        self.EDIT = "https://external.example/users/{}/edit"
        requests.get(self.EDIT.format(uid))

    def test_dynamic(self, uid, pattern):
        self.EDIT = pattern
        requests.get(self.EDIT.format(uid))
