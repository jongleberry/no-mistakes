from django.test import TransactionTestCase

class Users(TransactionTestCase):
    def test_user(self):
        self.client.get(f"/users/{self.uid}/edit")
