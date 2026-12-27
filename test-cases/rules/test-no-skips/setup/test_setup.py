import unittest


class Connection(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        if offline():
            raise unittest.SkipTest("offline")

    def setUp(self):
        self.assertTrue(ready())

    def test_ready(self):
        self.assertTrue(ready())
