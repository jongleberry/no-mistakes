from pytest import MonkeyPatch as MP


def test_alias():
    with MP.context() as mp:
        mp.setattr("shop.pricing.price", lambda: 2)
