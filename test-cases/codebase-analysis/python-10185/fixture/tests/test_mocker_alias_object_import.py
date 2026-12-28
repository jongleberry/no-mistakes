import shop.pricing
def test_price(mocker):
    p = mocker.patch
    p.object(shop.pricing, "price")
