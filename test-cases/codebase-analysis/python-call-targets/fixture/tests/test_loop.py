from contextlib import nullcontext
from unittest.mock import patch


def test_loop():
    context = nullcontext
    for _ in (0, 1):
        with context("shop.cache.store"):
            pass
        context = patch
