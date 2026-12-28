from support import patch


def test_export():
    with patch("shop.pricing.price"):
        pass
