from mocker_base import Base


class TestPrice(Base):
    def test_price(self):
        self.tools.patch("shop.pricing.price")
