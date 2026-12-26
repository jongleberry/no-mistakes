import sys

import pytest

if sys.platform != "win32":

    @pytest.fixture(autouse=True)
    def umask():
        return 0o22


@pytest.fixture
def conditional_row():
    return "row"
