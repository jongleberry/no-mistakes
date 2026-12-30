from unittest import mock

def test_patch():
    with mock.patch("alias.price.price", 2):
        pass
