import unittest
from shop.pricing import total

class BaseCase(unittest.TestCase):
    def setUp(self):
        self.t = total(1)
