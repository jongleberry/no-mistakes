from reexported.shared import fixture

LOCALE = "C"


@fixture(autouse=True)
def frozen_locale(monkeypatch):
    monkeypatch.setenv("LC_ALL", LOCALE)
