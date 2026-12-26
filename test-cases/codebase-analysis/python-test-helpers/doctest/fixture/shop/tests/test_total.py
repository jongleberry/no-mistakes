from shop.tests.money import cents
from shop.tests.rows import row


def test_total(rate):
    assert cents(rate) == 100


def test_name():
    assert row("tea")["name"] == "tea"
