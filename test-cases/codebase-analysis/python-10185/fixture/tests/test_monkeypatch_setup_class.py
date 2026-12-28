class TestPrice:
    @classmethod
    def setup_class(cls, monkeypatch):
        cls.tools = monkeypatch

    def test_price(self):
        self.tools.delattr("shop.pricing.price")
