import pytest

from shop.db import connect, reset


@pytest.fixture(autouse=True)
def clean_db():
    yield
    reset()


@pytest.fixture
def db():
    return connect()
