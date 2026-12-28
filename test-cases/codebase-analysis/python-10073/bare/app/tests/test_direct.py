from unittest.mock import patch


def test_direct():
    with patch("redis_direct.get"):
        pass
