from django.test import SimpleTestCase


class SetupTest(SimpleTestCase):
    def test_comments(self):
        self.assertTrue("comments".isidentifier())
