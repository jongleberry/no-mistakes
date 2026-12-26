import pytest


@pytest.fixture
def marker_session():
    return "session"


@pytest.fixture
def marker_row():
    return "row"
