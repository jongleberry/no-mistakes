import pytest


@pytest.fixture
def warm(cache):
    cache["warm"] = True


def test_unused():
    assert True
