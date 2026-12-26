import pytest


@pytest.fixture(autouse=True)
def warm(cache):
    cache["warm"] = True


def test_module():
    assert True
