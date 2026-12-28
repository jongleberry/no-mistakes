import pytest


@pytest.fixture
def m(mocker):
    try:
        yield mocker
    finally:
        mocker.stopall()


def test_price(m):
    m.patch("shop.pricing.price")
