import pytest


def test_nested_keyword():
    with pytest.MonkeyPatch.context() as ctx:
        with ctx.context() as inner:
            inner.setattr("shop.pricing.price", name=lambda: 2)
            inner.setattr("shop.missing_nested_keyword.price", name=lambda: 2)
            inner.setattr(input(), name=lambda: 2)
