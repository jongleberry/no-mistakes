def test_patch(monkeypatch):
    monkeypatch.setattr("src.inner.price.VALUE", 2)
