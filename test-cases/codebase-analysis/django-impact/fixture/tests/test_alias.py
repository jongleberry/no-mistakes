from django.core.management import call_command as invoke


def test_alias():
    invoke("tally")
