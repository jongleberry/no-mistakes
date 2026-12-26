from ..factories import make_cart


def test_api(token):
    assert token and make_cart()
