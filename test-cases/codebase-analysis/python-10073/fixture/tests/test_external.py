import pytest
from support import patch


def external(mp):
    mp.setattr("builtins.input", lambda: None)
    mp.setattr("builtins.input", name=lambda: None)
    mp.delattr("builtins.input")
    mp.setattr("requests.get", lambda: None)
    mp.setattr("requests.get", name=lambda: None)
    mp.delattr("requests.get")


def forward(receiver):
    external(receiver)


def test_external(monkeypatch):
    monkeypatch.setattr("builtins.input", lambda: None)
    monkeypatch.setattr("builtins.input", name=lambda: None)
    monkeypatch.delattr("builtins.input")
    monkeypatch.setattr("requests.get", lambda: None)
    monkeypatch.setattr("requests.get", name=lambda: None)
    monkeypatch.delattr("requests.get")
    monkeypatch.setattr("absent.pricing.price", 2)
    external(monkeypatch)
    forward(monkeypatch)
    with monkeypatch.context() as scoped:
        scoped.setattr("builtins.input", lambda: "")
        scoped.setattr("requests.get", lambda: None)
    with pytest.MonkeyPatch.context() as scoped:
        scoped.setattr("builtins.input", lambda: None)
        scoped.setattr("builtins.input", name=lambda: None)
        scoped.delattr("builtins.input")
        scoped.setattr("requests.get", lambda: None)
        scoped.setattr("requests.get", name=lambda: None)
        scoped.delattr("requests.get")
    with patch("requests.get"):
        pass
