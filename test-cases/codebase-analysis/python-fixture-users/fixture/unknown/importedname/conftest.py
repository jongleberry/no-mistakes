import pytest

from importedname.shared import vcr_config


@pytest.fixture
def importedname_row():
    return "row"
