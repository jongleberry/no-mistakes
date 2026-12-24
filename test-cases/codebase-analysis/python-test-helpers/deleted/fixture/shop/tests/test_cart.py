from .factories import make_cart


def test_cart():
    assert make_cart() == []
