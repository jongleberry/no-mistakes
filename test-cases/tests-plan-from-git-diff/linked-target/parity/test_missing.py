def test_missing(monkeypatch):
    monkeypatch.setattr("src.inner.missing.VALUE", 2)
