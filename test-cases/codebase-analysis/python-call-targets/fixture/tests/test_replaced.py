from unittest.mock import patch
from helpers import *


alias = patch


def test_replaced():
    assert patch("shop.cache.store")
    target = "shop.cache.store"
    assert patch(target)
    assert alias("shop.cache.store")
    assert patch("shadowed.views.store")
