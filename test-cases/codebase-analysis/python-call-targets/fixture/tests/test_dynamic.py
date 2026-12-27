from importlib import import_module as load
from unittest.mock import patch


def test_dynamic(monkeypatch):
    target = "shop.cache"
    load(target)
    patch(target + ".store")
    monkeypatch.delattr(target + ".store")
    load(".cache", target)
    patch("isolated.views.store")
