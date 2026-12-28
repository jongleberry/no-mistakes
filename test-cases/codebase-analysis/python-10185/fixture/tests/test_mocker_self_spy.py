import pytest


class TestPrice:
    @pytest.fixture(autouse=True)
    def fixture(self, mocker):
        self.tools = mocker

    def test_price(self):
        self.tools.spy(subject(), "price")
