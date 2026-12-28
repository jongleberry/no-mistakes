class TestPrice:
    def setUp(self, mocker):
        self.tools = mocker

    def test_price(self):
        self.tools.patch("shop.pricing.price")
