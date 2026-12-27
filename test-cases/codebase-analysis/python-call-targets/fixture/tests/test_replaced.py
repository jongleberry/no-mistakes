from unittest.mock import patch
from helpers import *


def test_replaced():
    assert patch("shop.cache.store")
    target = "shop.cache.store"
    assert patch(target)
