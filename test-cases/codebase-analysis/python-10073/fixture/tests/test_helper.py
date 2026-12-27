def stub(monkeypatch):
    monkeypatch.setattr("shop.pricing.price", lambda: 2)


def test_helper(monkeypatch):
    stub(monkeypatch)
