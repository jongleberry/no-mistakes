import pytest


@pytest.fixture
def patch_target(monkeypatch):
    monkeypatch.setattr("redis_fixture.get", lambda: 2)
    yield
