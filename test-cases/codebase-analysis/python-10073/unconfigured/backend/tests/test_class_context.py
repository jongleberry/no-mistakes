from pytest import MonkeyPatch


def test_class_context():
    with MonkeyPatch.context() as patches:
        patches.setattr("shop_class_context.pricing.price", lambda: 2)
        patches.setattr("lib_class_context.pricing.price", lambda: 2)
