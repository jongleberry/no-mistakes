import os

import pytest

os.environ["REGION"] = "test"


@pytest.fixture
def effects_row():
    return "row"
