import pytest

NAMES = ["db"]


@pytest.mark.usefixtures(*NAMES)
def test_other():
    assert True
