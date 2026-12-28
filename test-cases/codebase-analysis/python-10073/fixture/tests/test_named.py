from pytest import MonkeyPatch


def test_named():
    with MonkeyPatch.context() as mp:
        mp.setattr("shop.pricing.price", lambda: 2)
