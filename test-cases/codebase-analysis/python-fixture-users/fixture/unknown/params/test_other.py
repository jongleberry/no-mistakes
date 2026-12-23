import pytest


@pytest.mark.parametrize(
    "size", [1, pytest.param(2, marks=pytest.mark.usefixtures("params_session"))]
)
def test_other(size):
    assert size
