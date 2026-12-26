import pytest

import alias.shared as shared

customer = shared.alias_account


@pytest.fixture
def alias_row():
    return "row"
