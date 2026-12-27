import pytest as pt
from pytest import skip as pause
from unittest import TestCase


def test_return():
    return pt.skip("offline")


def test_arguments():
    display(pause("unavailable"))


def test_assignment():
    outcome = pt.xfail("pending")


def test_short_circuit():
    return offline and pt.skip("missing platform")


def test_fallback():
    ready or pause("not ready")


def test_branch():
    return pt.xfail("known") if broken else check()


def test_condition():
    if pt.skip("early"):
        return


class Network(TestCase):
    def test_endpoint(self):
        return self.skipTest("no endpoint")


def test_deferred():
    callback = lambda: pt.skip("unused")
    items = (pt.skip("lazy") for _ in data)
    False and pause("never")
    True or pt.xfail("never")

    def inner():
        return pt.skip("nested")


def test_shadow(pt, pause):
    return pt.skip(pause("fixture"))


def test_comprehension():
    clients = [pt.skip() for pt in services]
    return pt.skip("outside")
