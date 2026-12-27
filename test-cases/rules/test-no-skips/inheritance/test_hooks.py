import pytest
import unittest
from unittest import SkipTest as Offline

def setUpModule():
    raise Offline("module setup")

def tearDownModule():
    raise unittest.SkipTest("module teardown")

def setup_module(module):
    pytest.skip("pytest module setup")

def teardown_module():
    pytest.importorskip("optional")

def setup_function(function):
    if offline:
        raise Offline("function setup")

def teardown_function():
    pytest.xfail("function teardown")

def test_run():
    assert live()

class TestService:
    @classmethod
    def setup_class(cls):
        pytest.skip("class setup")

    @classmethod
    def teardown_class(cls):
        raise Offline("class teardown")

    def setup_method(self):
        pytest.skip("method setup")

    def teardown_method(self, method):
        if offline:
            pytest.skip("method teardown")

    def test_ready(self):
        assert hook_ready()

class Case(unittest.TestCase):
    def test_unit(self):
        assert unit()

def helper():
    raise Offline("unused")

class Helper:
    def setup_method(self):
        pytest.skip("not collected")
