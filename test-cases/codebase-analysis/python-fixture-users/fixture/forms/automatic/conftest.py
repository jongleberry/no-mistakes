import pytest


@pytest.fixture(autouse=True)
def clock(zone):
    return zone


@pytest.fixture
def zone():
    return "utc"
