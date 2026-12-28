import pytest


@pytest.fixture
def m():
    return object()


@pytest.fixture
def patcher(m):
    return m


class TestPrice:
    @pytest.fixture
    def m(self, mocker):
        return mocker

    def test_price(self, patcher):
        patcher.patch("shop.pricing.price")
