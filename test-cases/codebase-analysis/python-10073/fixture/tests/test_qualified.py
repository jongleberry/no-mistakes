import pytest


def test_qualified():
    with pytest.MonkeyPatch.context() as mp:
        mp.setattr("shop.pricing.price", lambda: 2)
