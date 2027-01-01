from django.test import SimpleTestCase


class SetupTest(SimpleTestCase):
    def test_ini_options(self):
        self.assertTrue("ini_options".isidentifier())
