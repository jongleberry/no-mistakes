from django.test import TestCase
from unittest import skip

class BeaconChecks(TestCase):
    @skip("offline")
    def test_dark(self):
        assert False

    def test_blue(self):
        pulse = 7
        self.assertEqual(pulse * 2, 14)

    def test_red(self):
        pulse = 7
        self.assertEqual(pulse * 2, 14)
