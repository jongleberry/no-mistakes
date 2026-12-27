from importlib import import_module


def test_relative():
    import_module("..cache", package="shop.views")
