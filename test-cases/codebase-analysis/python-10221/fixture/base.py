import pytest


class PriceBase:
    @pytest.fixture
    def m(self, mocker):
        if mocker:
            return mocker
        return None
