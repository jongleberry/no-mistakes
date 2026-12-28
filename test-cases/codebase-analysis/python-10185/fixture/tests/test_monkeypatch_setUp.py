class TestPrice:
    def setUp(self, monkeypatch):
        self.tools = monkeypatch

    def test_price(self):
        self.tools.delattr("shop.pricing.price")
