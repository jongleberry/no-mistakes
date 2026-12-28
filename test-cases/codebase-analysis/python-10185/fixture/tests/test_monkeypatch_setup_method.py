class TestPrice:
    def setup_method(self, monkeypatch):
        self.tools = monkeypatch

    def test_price(self):
        self.tools.delattr("shop.pricing.price")
