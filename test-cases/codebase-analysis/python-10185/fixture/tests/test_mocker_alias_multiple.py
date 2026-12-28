def test_price(mocker):
    p = mocker.patch
    p.multiple("shop.pricing", price=2)
