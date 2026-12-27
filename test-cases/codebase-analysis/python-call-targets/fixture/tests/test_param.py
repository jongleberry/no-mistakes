import pytest


class Recorder:
    def setattr(self, *args):
        pass


@pytest.mark.parametrize("monkeypatch", [Recorder()])
def test_value(monkeypatch):
    monkeypatch.setattr("shop.cache.store", 1)


@pytest.mark.parametrize(["monkeypatch"], [pytest.param(Recorder())], indirect=[])
class TestValues:
    def test_value(self, monkeypatch):
        monkeypatch.setattr("shop.cache.store", 1)
