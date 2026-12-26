import unittest

import pytest


@pytest.mark.usefixtures("db")
class OrderCase(unittest.TestCase):
    def test_order(self):
        self.assertTrue(True)
