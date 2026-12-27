from unittest.mock import patch as replace
from helpers import *


def test_retained():
    with replace("shop.cache.store"):
        pass
