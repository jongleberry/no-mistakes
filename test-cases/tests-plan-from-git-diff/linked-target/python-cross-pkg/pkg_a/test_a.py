from unittest.mock import patch
from shared_lib.alias.price import PRICE

def test_a():
    with patch("shared_lib.alias.price.PRICE", 2):
        assert PRICE == 1
