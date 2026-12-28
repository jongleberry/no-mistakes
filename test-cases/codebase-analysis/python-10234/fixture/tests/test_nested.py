import pytest


def inner(value):
    return value


def outer(value):
    return value


@pytest.fixture
def patcher(mocker):
    return outer(inner(mocker))


def test_price(patcher):
    patcher.patch("shop.pricing.price")
