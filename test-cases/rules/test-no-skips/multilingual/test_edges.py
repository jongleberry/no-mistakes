import unittest
import pytest as pt

pytestmark = [pt.mark.skip(reason="paused")]

@unittest.skip("later")
class Deferred(unittest.TestCase):
    @unittest.skipIf(offline, "offline")
    def test_network(self):
        self.skipTest("pending")

    def test_one(self):
        self.assertEqual(score(), 42)

    def test_two(self):
        self.assertEqual(score(), 42)

@pt.mark.parametrize("x", [1, 2])
def test_param_a(x):
    assert score() == x

@pt.mark.parametrize("x", [3, 4])
def test_param_b(x):
    assert score() == x

@pt.mark.xfail
def test_pending():
    if offline:
        pt.skip("offline")

def helper():
    pt.skip("not a test")

def test_literal():
    assert "pytest.skip()" != ""

def test_shadow(pt):
    pt.skip("fixture method")

class NotTests:
    @pt.mark.skip
    def test_helper(self):
        return 1

class TestTemplate:
    __test__ = False

    @pt.mark.skip(reason="excluded")
    def test_a(self):
        assert template()

    def test_b(self):
        assert template()

@pt.mark.skip(reason="never collected")
class TestConstructor:
    def __init__(self, data):
        self.data = data

    def test_a(self):
        assert construction()

    def test_b(self):
        assert construction()

class TestFactory:
    def __new__(cls):
        return object.__new__(cls)

    @pt.mark.skip
    def test_helper(self):
        assert construction()

from unittest import SkipTest as Offline

class TestExceptions(unittest.TestCase):
    def __init__(self, methodName):
        super().__init__(methodName)

    def test_raise(self):
        raise unittest.SkipTest("offline")

    def test_guarded(self):
        if offline:
            raise Offline

    def test_shadow(self):
        Offline = RuntimeError
        raise Offline
