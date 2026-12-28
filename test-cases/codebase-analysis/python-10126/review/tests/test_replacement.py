from unittest.mock import patch


@patch("os.getcwd", new=lambda: ".")
def test_replacement(mocker):
    mocker.patch("luma.rates.RATE")
