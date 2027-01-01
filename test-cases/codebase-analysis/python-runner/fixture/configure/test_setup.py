from django.test import SimpleTestCase


class SetupTest(SimpleTestCase):
    def test_configure(self):
        self.assertTrue("configure".isidentifier())
