def test_price(mocker):
    p = mocker.patch
    p("shop.pricing.price")
