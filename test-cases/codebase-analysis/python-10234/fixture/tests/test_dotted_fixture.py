from tests import base


class TestPrice(base.PriceBase):
    def test_price(self, patcher):
        patcher.patch("shop.pricing.price")
