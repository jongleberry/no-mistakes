import pytest
import unittest

pytestmark = []
if no_device:
    pytestmark = pytest.mark.skip(reason="device")
if offline:
    raise unittest.SkipTest("offline")

class TestConditional:
    if no_service:
        pytestmark = pytest.mark.skip

    def test_service(self):
        assert active()

class TestCleared:
    if no_device:
        pytestmark = pytest.mark.skip
    pytestmark = []

    def test_active(self):
        assert configured()

def test_one():
    assert connected()

def test_two():
    assert connected()
