import pytest

from imported.shared import imported_account


@pytest.fixture
def imported_row():
    return "row"
