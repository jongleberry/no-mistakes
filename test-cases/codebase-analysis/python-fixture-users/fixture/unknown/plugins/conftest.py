import pytest

pytest_plugins = ["plugins.fixtures"]


@pytest.fixture
def plugins_row():
    return "row"
