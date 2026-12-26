from core.clock import now
from shared.money import cents


def test_price():
    assert cents(1) + now() == 100
