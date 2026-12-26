import pytest
from fastapi.testclient import TestClient

from shop.db import connect


@pytest.fixture
def db():
    return connect()


@pytest.fixture
def test_client(db):
    return TestClient(db)
