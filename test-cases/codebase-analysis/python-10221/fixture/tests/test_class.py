import pytest


class TestPrice(object):
    @pytest.fixture
    def m(self, mocker):
        return mocker

    def test_price(self, m):
        m.patch("shop.pricing.price")
