def test_same(monkeypatch):
    with monkeypatch.context() as monkeypatch:
        monkeypatch.setattr("shop.pricing.price", lambda: 2)
