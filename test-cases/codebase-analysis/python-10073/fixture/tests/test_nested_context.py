import pytest


def test_nested_context():
    with pytest.MonkeyPatch.context() as ctx:
        with ctx.context() as inner:
            inner.delattr("shop.pricing.price")
            inner.delattr("shop.missing_nested_context.price")
            inner.delattr(input())
