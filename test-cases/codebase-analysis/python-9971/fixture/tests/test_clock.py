import unittest
from unittest.mock import patch

class ClockTest(unittest.TestCase):
    @patch('shop.clock.now')
    def setUp(self, now):
        self.now = now
    def test_now(self):
        assert self.now is not None
