def swap(mp):
    with mp.context() as scoped:
        scoped.setattr("shop.pricing.price", lambda: 2)
        scoped.setattr("shop.missing_helper_context.price", lambda: 2)
        scoped.setattr(input(), lambda: 2)


def test_helper_context(monkeypatch):
    swap(monkeypatch)
