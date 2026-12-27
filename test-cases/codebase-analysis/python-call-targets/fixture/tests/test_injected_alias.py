from unittest.mock import patch
from decorators import *


@patch("time.time")
def test_price(monkeypatch):
    monkeypatch.setattr("shop.cache.store", 1)
