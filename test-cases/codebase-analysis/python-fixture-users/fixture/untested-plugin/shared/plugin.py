import pytest
from app.db import connect


@pytest.fixture
def shared_db():
    return connect()
