import pytest

pytestmark = pytest.mark.usefixtures("db")


def test_module():
    assert True
