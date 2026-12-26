import shop


def test_order():
    assert shop.Order([1]).items == [1]
