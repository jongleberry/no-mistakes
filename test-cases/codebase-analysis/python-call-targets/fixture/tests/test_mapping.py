import os
from unittest.mock import patch

import pytest


def test_mapping():
    state = {}
    with patch.dict(state, {"price": 10}), patch.dict(os.environ, {"MODE": "test"}):
        assert state["price"] == 10


class TestRecorder:
    @pytest.fixture
    def monkeypatch(self):
        return self

    def setattr(self, *args):
        pass

    def test_record(self, monkeypatch):
        monkeypatch.setattr("shop.cache.store", 1)
