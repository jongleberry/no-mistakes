from .helpers import mocker


def test_local(mocker):
    mocker.patch("luma.rates.RATE")
