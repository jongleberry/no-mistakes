from django.core import management


def test_module():
    management.call_command("tally")
