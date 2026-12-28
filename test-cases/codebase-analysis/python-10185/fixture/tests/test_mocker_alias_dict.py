def test_price(mocker):
    p = mocker.patch
    p.dict("shop.pricing.settings", {})
