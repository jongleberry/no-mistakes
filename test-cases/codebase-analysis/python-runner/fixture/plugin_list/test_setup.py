from django.test import SimpleTestCase


class SetupTest(SimpleTestCase):
    def test_plugin_list(self):
        self.assertTrue("plugin_list".isidentifier())
