from support import patch


def test_export():
    with patch("shop_reexport.pricing.price"):
        pass
    with patch("lib_reexport.pricing.price"):
        pass
