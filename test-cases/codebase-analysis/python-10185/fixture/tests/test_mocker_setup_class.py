class TestPrice:
    @classmethod
    def setup_class(cls, mocker):
        cls.tools = mocker

    def test_price(self):
        self.tools.patch("shop.pricing.price")
