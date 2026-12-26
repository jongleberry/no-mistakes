from reexported.shared import fixture


@fixture(autouse=True)
def frozen_zone(monkeypatch):
    monkeypatch.setenv("ZONE", "UTC")
