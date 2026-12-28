import pytest


def make_base():
    class PriceBase:
        @pytest.fixture
        def patcher(self, mocker):
            return mocker

    return PriceBase


Base = make_base()


class TestPrice(Base):
    def test_price(self, patcher):
        patcher.patch("shop.pricing.price")
