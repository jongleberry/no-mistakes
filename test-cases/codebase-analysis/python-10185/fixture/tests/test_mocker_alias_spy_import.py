import shop.pricing
def test_price(mocker):
    p = mocker.spy
    p(shop.pricing, "price")
