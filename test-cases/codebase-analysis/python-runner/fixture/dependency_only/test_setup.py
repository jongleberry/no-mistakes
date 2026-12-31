from django.test import SimpleTestCase


class SetupTest(SimpleTestCase):
    def test_collection(self):
        self.assertTrue("collection".isidentifier())
