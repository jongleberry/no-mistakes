import pytest


def test_nested_set():
    with pytest.MonkeyPatch.context() as ctx:
        with ctx.context() as inner:
            inner.setattr("shop.pricing.price", lambda: 2)
            inner.setattr("shop.missing_nested_set.price", lambda: 2)
            inner.setattr(input(), lambda: 2)
