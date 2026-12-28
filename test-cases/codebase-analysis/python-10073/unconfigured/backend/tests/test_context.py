def test_context(monkeypatch):
    with monkeypatch.context() as patches:
        patches.setattr("shop_context.pricing.price", lambda: 2)
        patches.setattr("lib_context.pricing.price", lambda: 2)
