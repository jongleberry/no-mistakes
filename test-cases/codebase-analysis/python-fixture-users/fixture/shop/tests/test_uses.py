import pytest


@pytest.mark.usefixtures("db")
def test_uses():
    assert True
