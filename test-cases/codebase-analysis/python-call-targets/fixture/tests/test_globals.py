from unittest.mock import patch
from helpers import *


def install():
    global alias
    alias = patch


install()


def test_alias():
    alias("shop.cache.store")
