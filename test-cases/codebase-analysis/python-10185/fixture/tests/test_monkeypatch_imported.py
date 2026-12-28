from monkeypatch_base import Base


class TestPrice(Base):
    def test_price(self):
        self.tools.delattr("shop.pricing.price")
