from django.test import SimpleTestCase


class SetupTest(SimpleTestCase):
    def test_bootstrap(self):
        self.assertTrue("bootstrap".isidentifier())
