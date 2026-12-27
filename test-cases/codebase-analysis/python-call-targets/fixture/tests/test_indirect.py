import pytest


@pytest.mark.parametrize("monkeypatch", [None], indirect=True)
def test_indirect(monkeypatch):
    monkeypatch.setattr("shop.cache.store", 1)
