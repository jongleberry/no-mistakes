import requests

class Users:
    def setup_method(self):
        self.session = requests.Session()

    def test_lookup(self):
        self.session.get(f"http://localhost:8000/users/{self.uid}/edit")
