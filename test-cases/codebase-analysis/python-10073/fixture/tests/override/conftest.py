import pytest


@pytest.fixture
def monkeypatch():
    return Recorder()


class Recorder:
    def context(self):
        from contextlib import nullcontext
        return nullcontext(self)

    def setattr(self, *args):
        pass
