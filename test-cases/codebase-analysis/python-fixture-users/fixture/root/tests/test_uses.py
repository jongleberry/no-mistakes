import pytest


@pytest.mark.usefixtures("user")
def test_uses():
    assert True
