def test_price(yield_monkeypatch):
    yield_monkeypatch.delattr("shop.pricing.price")
