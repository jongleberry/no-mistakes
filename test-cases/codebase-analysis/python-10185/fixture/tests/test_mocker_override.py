import pytest


@pytest.fixture
def mocker():
    return other


def test_price(mocker):
    mocker.patch("shop.pricing.price")
