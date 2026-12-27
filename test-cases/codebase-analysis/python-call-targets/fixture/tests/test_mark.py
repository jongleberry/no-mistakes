from pytest import mark


pytestmark = [mark.parametrize("monkeypatch", [object()])]


def test_mark(monkeypatch):
    if hasattr(monkeypatch, "setattr"):
        monkeypatch.setattr("shop.cache.store", 1)
