from retained import patch


def test_retained():
    with patch("shop.pricing.price"):
        pass
