import os

import pytest

IN_CI = os.environ.get("CI") == "true"


@pytest.fixture(autouse=IN_CI)
def maybe_clock():
    return 0


@pytest.fixture
def maybe_row():
    return "row"
