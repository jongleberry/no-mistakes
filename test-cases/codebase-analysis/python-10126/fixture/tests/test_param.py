import pytest
from unittest.mock import patch


@pytest.mark.parametrize("mocker", [object()])
def test_direct(mocker):
    mocker.patch("luma.rates.RATE")


@patch("os.getcwd")
def test_injected(mocker):
    mocker.patch("luma.rates.RATE")


class TestLocal:
    @pytest.fixture
    def mocker(self):
        return object()

    def test_local(self, mocker):
        mocker.patch("luma.rates.RATE")
