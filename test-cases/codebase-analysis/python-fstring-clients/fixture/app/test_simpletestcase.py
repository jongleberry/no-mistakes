from django.test import SimpleTestCase

class Users(SimpleTestCase):
    def test_user(self):
        self.client.get(f"/users/{self.uid}/edit")
