import pytest


@pytest.fixture
def tool(tool):
    return tool


class TestPrice:
    @pytest.fixture
    def tool(self, tool):
        return tool

    def test_price(self, chain):
        chain.patch("shop.pricing.price")
