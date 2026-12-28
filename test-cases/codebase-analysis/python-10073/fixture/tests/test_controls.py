from contextlib import nullcontext


class Recorder:
    def context(self):
        return nullcontext(self)

    def delattr(self, name):
        pass

    def setattr(self, *args):
        pass


def record(monkeypatch, mp):
    monkeypatch.setattr("shop.pricing.price", 2)
    mp.setattr(input(), 2)


def test_controls(monkeypatch):
    recorder = Recorder()
    record(recorder, recorder)
    recorder.setattr("shop.pricing.price", 2)
    monkeypatch.setattr(recorder, "setattr", None)
    monkeypatch.setattr(recorder, name="setattr", value=None)


def ordinary_context(receiver):
    with receiver.context() as scoped:
        scoped.setattr("shop.pricing.price", 2)
        scoped.delattr(input())


def test_ordinary_context():
    ordinary_context(Recorder())
