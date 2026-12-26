import os

import pytest
import requests


def pytest_configure(config):
    os.environ["MODE"] = "test"


@pytest.fixture
def orders():
    return requests.get("http://localhost:8080/orders")
