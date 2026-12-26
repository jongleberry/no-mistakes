import pytest

pytest_plugins = ["hookplugin.timing"]


@pytest.fixture
def hookplugin_row():
    return "row"
