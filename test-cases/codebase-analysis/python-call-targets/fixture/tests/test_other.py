from unittest.mock import patch


def update():
    pass


def test_other(patch):
    patch("shop.cache.store")
