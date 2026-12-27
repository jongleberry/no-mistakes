def test_m(monkeypatch):
    monkeypatch.setattr("shop.pricing.price", lambda: 3)
