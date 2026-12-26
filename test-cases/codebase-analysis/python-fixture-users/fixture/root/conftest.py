import pytest


@pytest.fixture(autouse=True)
def clean_env(monkeypatch):
    monkeypatch.delenv("MODE", raising=False)


@pytest.fixture
def user():
    return "ada"
