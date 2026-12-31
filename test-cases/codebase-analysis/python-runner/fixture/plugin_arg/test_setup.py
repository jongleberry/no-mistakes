from django.test import SimpleTestCase


class SetupTest(SimpleTestCase):
    def test_plugin_arg(self):
        self.assertTrue("plugin_arg".isidentifier())
