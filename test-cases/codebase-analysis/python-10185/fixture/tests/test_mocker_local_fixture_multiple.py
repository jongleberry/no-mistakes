import pytest


@pytest.fixture
def m(mocker):
    return mocker


def test_price(m):
    m.patch.multiple("shop.pricing", price=2)
