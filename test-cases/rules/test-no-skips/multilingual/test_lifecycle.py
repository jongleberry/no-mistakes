import pytest as pt
import unittest as ut
from pytest import xfail as pending
from unittest import TestCase as Case


class Network(Case):
    def setUp(self):
        self.skipTest("offline")

    @classmethod
    def setUpClass(cls):
        raise ut.SkipTest("missing server")

    def tearDown(self):
        if offline:
            self.skipTest("cleanup unavailable")

    @classmethod
    def tearDownClass(cls):
        from unittest import SkipTest as Deferred
        raise Deferred("shutdown unavailable")

    def helper(self):
        self.skipTest("not a hook")

    def test_network(self):
        self.assertTrue(online())


class Unused(Case):
    def setUp(self):
        self.skipTest("no tests")


class TestPlain:
    def setUp(self):
        self.skipTest("not a TestCase")

    def test_plain(self):
        assert ready()


def test_failure():
    pt.xfail("known failure")


def test_conditional():
    if offline:
        pending("blocked")


def test_shadow(pending):
    pending("application fixture")


def test_rebound():
    pt = Client()
    pt.xfail("application method")


def helper():
    pt.xfail("not a test")
