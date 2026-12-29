from shop.price import value


def test_positive():
    assert value() > 0
