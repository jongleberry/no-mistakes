def apply(patches):
    patches.setattr("shop_helper.pricing.price", lambda: 2)
    patches.setattr("lib_helper.pricing.price", lambda: 2)


def test_helper(monkeypatch):
    apply(monkeypatch)
