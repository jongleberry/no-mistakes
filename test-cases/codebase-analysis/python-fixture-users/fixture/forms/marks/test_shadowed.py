import pytest


@pytest.fixture
def db():
    return "local"


@pytest.mark.usefixtures("db")
def test_local():
    assert True
