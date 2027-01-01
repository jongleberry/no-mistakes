from django import test


class DatesTest(test.SimpleTestCase):
    def test_day(self):
        self.assertIn("Mon", "Monday")
