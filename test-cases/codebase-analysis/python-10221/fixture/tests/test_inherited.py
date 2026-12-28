import pytest
from base import PriceBase


@pytest.fixture
def m():
    return object()


class TestPrice(PriceBase):
    def test_price(self, m):
        m.patch("shop.pricing.price")
