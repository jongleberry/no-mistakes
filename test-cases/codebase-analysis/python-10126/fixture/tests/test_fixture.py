import pytest


@pytest.fixture
def rate(mocker):
    return mocker.patch("luma.rates.RATE")


def test_rate(rate):
    assert rate
