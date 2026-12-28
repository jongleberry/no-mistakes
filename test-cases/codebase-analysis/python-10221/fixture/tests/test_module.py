import pytest


@pytest.fixture
def m(mocker):
    return mocker


def test_price(m):
    m.patch("shop.pricing.price")


class TestOther:
    @pytest.fixture
    def m(self):
        return object()
