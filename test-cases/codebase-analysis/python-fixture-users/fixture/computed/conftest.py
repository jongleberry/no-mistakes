import pytest

from shop.prices import price


@pytest.fixture
def ticket():
    return price(3)
