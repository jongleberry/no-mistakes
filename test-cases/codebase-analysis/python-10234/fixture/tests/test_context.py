import pytest


@pytest.fixture
def patcher():
    with pytest.MonkeyPatch.context() as mp:
        yield mp


def test_price(patcher):
    patcher.setattr("shop.pricing.price", 2)
