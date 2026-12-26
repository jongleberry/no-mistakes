import pytest


@pytest.mark.usefixtures("tmp_path", "db")
def test_function():
    assert True
