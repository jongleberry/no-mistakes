import pytest


@pytest.fixture
def m(mocker):
    return mocker


class TestPrice:
    @pytest.fixture
    def m(self):
        return object()

    def test_other(self, m):
        m.patch("shop.pricing.price")
