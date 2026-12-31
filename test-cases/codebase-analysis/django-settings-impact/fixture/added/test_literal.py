from django.core.management import call_command


def test_literal():
    call_command("tally")
    call_command("billing")
    call_command("reports")
    call_command("stock")
