import pytest


def test_triple_context():
    with pytest.MonkeyPatch.context() as ctx:
        with ctx.context() as inner:
            with inner.context() as scoped:
                scoped.setattr("shop.pricing.price", lambda: 2)
                scoped.setattr("shop.missing_triple_context.price", lambda: 2)
                scoped.setattr(input(), lambda: 2)
