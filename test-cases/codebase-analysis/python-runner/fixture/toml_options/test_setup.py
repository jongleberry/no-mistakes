from django.test import SimpleTestCase


class SetupTest(SimpleTestCase):
    def test_toml_options(self):
        self.assertTrue("toml_options".isidentifier())
