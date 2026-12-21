import pytest

FIXTURE_NAME = "connection"


@pytest.fixture(name=FIXTURE_NAME)
def make_connection(database):
    return database


def test_connection(connection):
    assert connection == "shared"
