from unittest import TestCase


class Example(TestCase):
    def test_alpha(self):
        self.assertTrue("alpha".isalpha())
