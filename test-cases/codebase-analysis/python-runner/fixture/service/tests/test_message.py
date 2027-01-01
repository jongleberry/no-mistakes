from django.test import SimpleTestCase


class MessageTest(SimpleTestCase):
    def test_message(self):
        self.assertEqual("hello".upper(), "HELLO")
