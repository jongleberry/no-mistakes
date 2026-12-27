from unittest.mock import patch as replace


@replace("shop.cache.Prices.current")
def test_mock(value):
    assert value


def test_delete(monkeypatch):
    monkeypatch.delattr("shop.cache.Prices.current")


def test_dict():
    with replace.dict("shop.cache.store", {"cost": 1}):
        pass
