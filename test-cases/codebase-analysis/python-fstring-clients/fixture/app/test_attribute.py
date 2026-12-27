import requests

class Users:
    def test_request(self, uid):
        self.session = requests.Session()
        self.session.get(f"http://localhost:8000/users/{uid}/edit")
