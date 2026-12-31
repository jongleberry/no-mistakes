import django.core.management as manager


def test_shop():
    manager.call_command(command_name="tally")
