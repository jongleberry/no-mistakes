def test_dynamic(monkeypatch):
    target = input()
    monkeypatch.setattr(target, name=lambda: 2)


def unknown(receiver):
    receiver.setattr(input(), 2)


def test_forwarded(monkeypatch):
    unknown(monkeypatch)


def test_missing(monkeypatch):
    monkeypatch.setattr("absent.pricing.price", 2)


def test_exported():
    from support import patch

    with patch(input()):
        pass
