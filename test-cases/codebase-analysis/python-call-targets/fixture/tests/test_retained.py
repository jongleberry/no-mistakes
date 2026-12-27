from unittest.mock import patch as replace
from helpers import *


alias = replace


def test_retained():
    with replace("shop.cache.store"):
        pass
    with alias("shop.cache.store"):
        pass
