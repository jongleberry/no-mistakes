import sys

import pytest

if sys.platform != "win32":

    @pytest.fixture(autouse=True)
    def zone(monkeypatch):
        monkeypatch.setenv("ZONE", "UTC")
