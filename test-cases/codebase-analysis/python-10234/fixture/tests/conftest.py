import pytest


@pytest.fixture
def chain(tool):
    return tool


@pytest.fixture
def tool(mocker):
    return mocker


@pytest.fixture
def forwarded(local):
    return local
