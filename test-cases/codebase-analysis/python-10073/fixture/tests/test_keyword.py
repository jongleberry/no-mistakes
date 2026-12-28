def test_keyword(monkeypatch):
    target = "shop.pricing.price"
    monkeypatch.setattr(target, name=lambda: 2)
