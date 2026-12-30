import importlib

def test_dynamic():
    assert importlib.import_module("alias.price").price == 1
