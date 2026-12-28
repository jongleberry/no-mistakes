class TestPrice:
    def setup_method(self, mocker):
        self.tools = mocker

    def test_price(self):
        self.tools.patch("shop.pricing.price")
