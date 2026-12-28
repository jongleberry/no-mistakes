import pytest


@pytest.fixture
def patcher():
    yield pytest.MonkeyPatch()


def test_price(patcher):
    patcher.setattr("shop.pricing.price", 2)
