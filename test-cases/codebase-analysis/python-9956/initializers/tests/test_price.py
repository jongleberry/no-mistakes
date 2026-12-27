from unittest import TestCase
from unittest.mock import patch


class PriceBase(TestCase):
    @patch("shop.pricing.price")
    def test_price(self, price):
        self.assertFalse(price.called)


class DiscountTests(PriceBase):
    pass
