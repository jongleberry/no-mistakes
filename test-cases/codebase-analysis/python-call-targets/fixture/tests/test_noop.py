import importlib


def test_noop():
    state: importlib.import_module("shop.cache") = {}
    other: importlib.import_module(__name__) = {}
    assert state == other
