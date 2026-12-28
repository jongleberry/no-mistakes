from django.test import LiveServerTestCase

class Users(LiveServerTestCase):
    def test_user(self):
        self.client.get(f"/users/{self.uid}/edit")
