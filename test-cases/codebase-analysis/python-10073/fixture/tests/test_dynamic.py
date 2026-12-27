def test_dynamic(monkeypatch):
    target = input()
    monkeypatch.setattr(target, name=lambda: 2)


def unknown(receiver):
    receiver.setattr(input(), 2)


def test_forwarded(monkeypatch):
    unknown(monkeypatch)


def test_missing(monkeypatch):
    monkeypatch.setattr("shop.missing.price", 2)


def test_exported():
    from support import patch

    with patch(input()):
        pass


def test_missing_in_regular_package(monkeypatch):
    monkeypatch.setattr("regular.missing.price", 2)
    monkeypatch.setattr("regular.Prices.price", 3)


def computed_context(receiver):
    with receiver.context() as scoped:
        scoped.delattr(input())


def test_computed_context(monkeypatch):
    computed_context(monkeypatch)
