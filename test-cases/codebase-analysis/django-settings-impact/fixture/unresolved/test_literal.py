from django.core.management import call_command


def test_literal():
    call_command("tally")
