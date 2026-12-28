from tests.factories import Base


class TestPrice(Base):
    def test_price(self, patcher):
        patcher.patch("shop.pricing.price")
        self.mp.setattr("shop.pricing.price", 2)
