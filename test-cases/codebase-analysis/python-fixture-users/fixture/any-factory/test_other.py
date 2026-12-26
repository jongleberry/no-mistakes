import pytest


def _session(db):
    return db


session = pytest.fixture(_session)


def test_other(session):
    assert session
