from django.core.management import call_command
from django.test import SimpleTestCase


class CommandTests(SimpleTestCase):
    def test_tally(self):
        self.assertEqual(call_command("tally"), "1")
        call_command("shared")
        call_command("missing")
