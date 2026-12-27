import requests

class Paths:
    EDIT = "/users/%s/edit"

def test_class(uid):
    requests.get(Paths.EDIT % uid)

class TestPaths:
    EDIT = "/users/{}/edit"

    def test_method(self, uid):
        requests.get(self.EDIT.format(uid))
