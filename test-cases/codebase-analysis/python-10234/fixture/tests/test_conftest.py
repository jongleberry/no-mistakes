import pytest


class TestPrice:
    @pytest.fixture
    def local(self, mocker):
        return mocker

    def test_price(self, forwarded):
        forwarded.patch("shop.pricing.price")
