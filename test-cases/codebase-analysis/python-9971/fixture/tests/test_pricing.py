import unittest
from shop.pricing import total

class PricingTest(unittest.TestCase):
    def setUp(self):
        self.x = 1
    def test_total(self):
        assert total(self.x) == 1
