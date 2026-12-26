import redis
from billing.ledger import total


def test_total():
    assert redis and total([1, 2]) == 3
