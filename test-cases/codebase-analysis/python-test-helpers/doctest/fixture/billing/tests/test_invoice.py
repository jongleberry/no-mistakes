from billing.tests.amounts import tax


def test_tax():
    assert tax(100) == 21
