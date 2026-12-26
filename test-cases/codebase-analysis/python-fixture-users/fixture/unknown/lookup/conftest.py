import pytest


@pytest.fixture
def lookup_base():
    return "base"


@pytest.fixture
def lookup_session(lookup_base):
    return lookup_base


@pytest.fixture
def lookup_row():
    return "row"
