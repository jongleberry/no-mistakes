class Recorder:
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
