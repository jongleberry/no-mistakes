from facade import patch


def test_shadow():
    patch("shop.pricing.price")
