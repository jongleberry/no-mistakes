import pytest

from importedhook.hooks import pytest_runtest_setup


@pytest.fixture
def importedhook_row():
    return "row"
