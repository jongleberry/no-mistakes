from unittest.mock import patch


def replace_patch():
    global patch
    patch = None


def initialize():
    state: replace_patch() = {}
    return state


initialize()


def test_annotation():
    patch("shop.cache.store")
