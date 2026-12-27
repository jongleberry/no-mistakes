import unittest


class Sample(unittest.TestCase):
    @unittest.skip("not ready")
    def test_one(self):
        self.assertTrue(True)  # noqa

    def test_two(self):
        self.assertTrue(True)
