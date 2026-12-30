def test_patch(monkeypatch):
    monkeypatch.setattr("src.sub.price.VALUE", 2)
