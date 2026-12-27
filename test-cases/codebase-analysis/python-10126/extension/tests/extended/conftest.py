import pytest


@pytest.fixture
def mocker(mocker):
    mocker.patch("luma.rates.RATE")
    return mocker
