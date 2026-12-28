import pytest


@pytest.fixture
def m(mocker):
    return mocker


def test_price(m):
    m.spy(subject(), "price")
