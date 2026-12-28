import pytest


@pytest.fixture
def m(mocker, wrapper):
    return wrapper(mocker)


def test_price(m):
    m.patch("shop.pricing.price")
