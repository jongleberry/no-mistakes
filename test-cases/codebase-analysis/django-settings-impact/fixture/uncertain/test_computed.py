from django.core.management import call_command


def test_dynamic():
    name = "tally"
    call_command(name)
