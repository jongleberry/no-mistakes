import pytest


@pytest.fixture
def m(mocker):
    return mocker


def test_price(m):
    m.patch.dict("shop.pricing.settings", {})
