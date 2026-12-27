from unittest.mock import patch


@patch("time.time")
def test_clock(monkeypatch):
    monkeypatch.setattr("shop.cache.store", 1)
    monkeypatch.setattr(__name__, 2)
