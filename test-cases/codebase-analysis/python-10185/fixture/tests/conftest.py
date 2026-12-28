import pytest


@pytest.fixture
def return_mocker(mocker):
    return mocker


@pytest.fixture
def yield_mocker(mocker):
    yield mocker


@pytest.fixture
def return_monkeypatch(monkeypatch):
    return monkeypatch


@pytest.fixture
def yield_monkeypatch(monkeypatch):
    yield monkeypatch
