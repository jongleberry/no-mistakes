import pytest


@pytest.fixture
def patcher():
    mp = pytest.MonkeyPatch()
    yield mp
    mp.undo()


def test_price(patcher):
    patcher.setattr("shop.pricing.price", 2)
