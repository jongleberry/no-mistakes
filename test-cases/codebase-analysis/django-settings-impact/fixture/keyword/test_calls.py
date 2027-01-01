from django.core.management import call_command

INSTALLED_APPS = ["shop"]


def test_computed():
    args = ("tally",)
    call_command(command_name=args[0])
