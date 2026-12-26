import pytest

NAME = "naming_session"


@pytest.fixture(name=NAME)
def make_session():
    return "session"


@pytest.fixture
def naming_row():
    return "row"
