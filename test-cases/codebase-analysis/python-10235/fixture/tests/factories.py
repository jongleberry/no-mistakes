import pytest


def make_base():
    class PriceBase:
        @pytest.fixture
        def patcher(self, mocker):
            return mocker

        @pytest.fixture(autouse=True)
        def prepare(self, monkeypatch):
            self.mp = monkeypatch

    return PriceBase


Base = make_base()
