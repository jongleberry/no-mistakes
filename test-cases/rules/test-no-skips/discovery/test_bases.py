from django.test import TestCase
from helpers import Mixin

class DjangoCases(TestCase):
    def test_first(self):
        self.assertTrue(active())

    def test_second(self):
        self.assertTrue(active())

class TestRemote(Mixin):
    def test_a(self):
        assert ready()

    def test_b(self):
        assert ready()

class Support(Mixin):
    def helper(self):
        return True
