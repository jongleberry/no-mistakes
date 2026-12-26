from tests.factories import make_cart


def test_cart():
    assert make_cart() == [1]
