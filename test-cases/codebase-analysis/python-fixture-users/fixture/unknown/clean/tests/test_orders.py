from hypothesis import given

from clean.tests.strategies import orders


@given(orders())
def test_orders(order):
    assert order["total"] >= 0
