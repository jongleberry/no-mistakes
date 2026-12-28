def test_nested(monkeypatch):
    def helper(mp):
        mp.setattr("shop.pricing.price", lambda: 1)

    helper(monkeypatch)


def test_unrelated():
    def helper(mp):
        mp.setattr(input(), 1)

    helper(object())
