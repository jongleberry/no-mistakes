import os

import pytest


def pytest_configure(config):
    os.environ["MODE"] = "test"


@pytest.fixture
def hooks_row():
    return "row"
