from django.test import TestCase

class Users(TestCase):
    def test_user(self):
        self.client.get(f"/users/{self.uid}/edit")
