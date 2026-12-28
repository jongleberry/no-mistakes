from unittest.mock import DEFAULT, patch


@patch("os.getcwd", new=DEFAULT)
def test_default(mocker):
    mocker.patch("luma.rates.RATE")


@patch.multiple("os", mocker=DEFAULT, create=True)
def test_keywords(*, mocker):
    mocker.patch("luma.rates.RATE")
