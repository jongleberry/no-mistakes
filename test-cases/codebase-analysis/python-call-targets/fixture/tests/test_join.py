from unittest.mock import patch, patch as safe
from helpers import *


def test_join():
    alias = safe
    if __name__ == "__main__":
        alias = patch
    alias("shop.cache.store")
