def test_price(monkeypatch):
    p = monkeypatch.setattr
    p("shop.pricing.price", 2)
