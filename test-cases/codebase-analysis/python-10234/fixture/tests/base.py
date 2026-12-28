import pytest


class PriceBase:
    @pytest.fixture
    def patcher(self, mocker):
        return mocker

    @pytest.fixture(autouse=True)
    def prepare(self, mocker):
        self.mocker = mocker
