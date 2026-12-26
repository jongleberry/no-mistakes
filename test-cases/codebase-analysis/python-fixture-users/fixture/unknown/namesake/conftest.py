import pytest


@pytest.fixture
def clean_row():
    """`clean` has a test that asks for this name, but not from here."""
    return "other row"


@pytest.fixture
def namesake_row():
    return "row"
