import pytest


@pytest.fixture
def broker_url():
    return "memory://"


@pytest.fixture
def chain_row():
    return "row"
