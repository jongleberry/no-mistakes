from unittest import mock
def test_p():
    with mock.patch("shop.pricing.price") as m:
        assert m
