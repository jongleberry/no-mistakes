import importlib
def test_i(): assert importlib.import_module("shop.pricing").price() == 1
