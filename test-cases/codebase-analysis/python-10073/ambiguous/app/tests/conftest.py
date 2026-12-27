import pytest


@pytest.fixture
def patch_target(monkeypatch):
    monkeypatch.setattr("shop_fixture.pricing.price", lambda: 2)
    yield
