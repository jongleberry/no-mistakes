import unittest


class Setup(unittest.TestCase):
    def setUp(self):
        self.enabled = True


OtherCase = type("OtherCase", (unittest.TestCase,), {"test_ok": lambda self: None})
