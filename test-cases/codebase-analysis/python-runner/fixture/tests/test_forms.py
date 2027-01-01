import django.test


class FormsTest(django.test.SimpleTestCase):
    def test_initial(self):
        self.assertFalse([])
