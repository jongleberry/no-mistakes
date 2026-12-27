def swap(mp):
    with mp.context() as scoped:
        scoped.setattr("shop.pricing.price", lambda: 2)
        scoped.setattr("shop.missing_forward_context.price", lambda: 2)
        scoped.setattr(input(), lambda: 2)


def forward(receiver):
    swap(receiver)


def test_forward_context(monkeypatch):
    forward(monkeypatch)
