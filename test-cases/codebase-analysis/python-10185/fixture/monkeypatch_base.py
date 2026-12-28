import pytest


class Base:
    @pytest.fixture(autouse=True)
    def fixture(self, monkeypatch):
        self.tools = monkeypatch
