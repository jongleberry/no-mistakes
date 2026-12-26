import pytest

pytestmark: list = [pytest.mark.slow, pytest.mark.usefixtures("db")]


def test_module():
    assert True
