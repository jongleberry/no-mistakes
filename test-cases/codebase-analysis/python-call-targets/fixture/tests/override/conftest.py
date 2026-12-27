import pytest


@pytest.fixture
def monkeypatch():
    return Recorder()


class Recorder:
    def setattr(self, *args):
        pass
