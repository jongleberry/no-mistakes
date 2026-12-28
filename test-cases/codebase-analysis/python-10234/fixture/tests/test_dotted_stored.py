from tests import base


class TestPrice(base.PriceBase):
    def test_price(self):
        self.mocker.patch("shop.pricing.price")
