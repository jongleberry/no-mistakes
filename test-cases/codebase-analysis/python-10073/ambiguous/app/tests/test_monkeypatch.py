def test_monkeypatch(monkeypatch):
    monkeypatch.setattr("shop_monkeypatch.pricing.price", lambda: 2)
