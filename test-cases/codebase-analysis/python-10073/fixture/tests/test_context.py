def test_context(monkeypatch):
    with monkeypatch.context() as mp:
        mp.setattr("shop.pricing.price", lambda: 1)
