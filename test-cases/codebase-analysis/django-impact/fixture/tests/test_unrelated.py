from django.core.management import call_command as invoke


def test_unrelated():
    name = "tally"
    invoke(name)


def helper(call_command):
    call_command("tally")
