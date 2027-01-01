def test_attribute(monkeypatch):
    monkeypatch.setattr("src.inner.price.Item.VALUE", 2)
