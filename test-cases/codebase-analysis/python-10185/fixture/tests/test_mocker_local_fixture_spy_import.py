import shop.pricing
import pytest


@pytest.fixture
def m(mocker):
    return mocker


def test_price(m):
    m.spy(shop.pricing, "price")
