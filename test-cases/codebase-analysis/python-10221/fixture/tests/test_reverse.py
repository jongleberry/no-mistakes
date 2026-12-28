import pytest


@pytest.fixture
def m():
    return object()


def test_price(m):
    m.patch("shop.pricing.price")


class TestOther:
    @pytest.fixture
    def m(self, mocker):
        return mocker
