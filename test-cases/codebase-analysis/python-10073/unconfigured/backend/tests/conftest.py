import pytest


@pytest.fixture
def patch_target(monkeypatch):
    monkeypatch.setattr("shop_fixture.pricing.price", lambda: 2)
    monkeypatch.setattr("lib_fixture.pricing.price", lambda: 2)
    yield
