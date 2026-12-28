import pytest


class Base:
    @pytest.fixture
    def patcher(self, m):
        return m


class TestPrice(Base):
    @pytest.fixture
    def m(self, mocker):
        return mocker

    def test_price(self, patcher):
        patcher.patch("shop.pricing.price")
