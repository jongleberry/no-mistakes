import pytest


class Root:
    @pytest.fixture
    def m(self):
        return object()


class Left(Root):
    pass


class Right(Root):
    @pytest.fixture
    def m(self, mocker):
        return mocker


class TestPrice(Left, Right):
    def test_price(self, m):
        m.patch("shop.pricing.price")
