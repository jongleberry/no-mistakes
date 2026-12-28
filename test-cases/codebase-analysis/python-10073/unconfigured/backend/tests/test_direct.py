from unittest.mock import patch


def test_direct():
    with patch("shop_direct.pricing.price"):
        pass
    with patch("lib_direct.pricing.price"):
        pass
