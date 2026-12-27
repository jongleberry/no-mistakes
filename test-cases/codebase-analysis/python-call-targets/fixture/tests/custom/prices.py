def check_price(monkeypatch):
    monkeypatch.setattr("shop.cache.Prices.current", 12)
