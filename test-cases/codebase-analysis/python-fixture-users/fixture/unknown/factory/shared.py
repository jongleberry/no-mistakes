import pytest


def make_reset(zone):
    @pytest.fixture(autouse=True)
    def set_zone(monkeypatch):
        monkeypatch.setenv("ZONE", zone)

    return set_zone


reset = make_reset("UTC")
