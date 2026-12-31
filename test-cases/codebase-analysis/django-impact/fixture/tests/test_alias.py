from shop.calendar_label import label
from django.core.management import call_command as invoke


def test_alias():
    assert label
    invoke("tally")
