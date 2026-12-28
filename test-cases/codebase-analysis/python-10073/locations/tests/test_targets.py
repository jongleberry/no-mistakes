import importlib
from unittest.mock import patch

from support import patch as exported


def swap(mp):
    mp.delattr("requests.get")
    mp.setattr("time.sleep", lambda seconds: None)


def test_external(monkeypatch):
    monkeypatch.setattr("requests.get", lambda: None)
    monkeypatch.setattr("time.sleep", lambda seconds: None)
    swap(monkeypatch)
    with monkeypatch.context() as scoped:
        scoped.setattr("requests.get", lambda: None)
        scoped.delattr("time.sleep")
    with exported("requests.get"), exported("time.sleep"):
        pass


def test_literal(monkeypatch):
    importlib.import_module("my-package")
    monkeypatch.setattr("my-package.value", 1)
    monkeypatch.delattr("my-package.value")
    with patch("my-package.value"), patch.dict("my-package.settings", {}):
        pass


def test_missing(monkeypatch):
    monkeypatch.setattr("shop.missing.price", 1)
