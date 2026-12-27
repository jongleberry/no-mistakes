def test_override(monkeypatch):
    monkeypatch.setattr("shop.cache.store", 1)
    monkeypatch.setattr(get_name(), 2)


def get_name():
    return "store"
