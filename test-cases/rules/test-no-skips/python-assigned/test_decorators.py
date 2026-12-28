import functools
import os
import pytest
import unittest
from proj import choose, configured, deco


@deco
def test_decorated():
    pytest.skip("inner")


def test_assigned():
    pytest.skip("inner")


test_assigned = deco(test_assigned)


@configured(debug=True)
def test_factory_decorated():
    pytest.skip("factory")


def test_factory_assigned():
    pytest.skip("factory")


test_factory_assigned = configured(debug=True)(test_factory_assigned)


class TestMethods:
    @deco
    def test_decorated(self):
        pytest.skip("method")

    def test_assigned(self):
        pytest.skip("method")

    test_assigned: object = deco(test_assigned)


@configured(debug=True)
class Decorated(unittest.TestCase):
    def test_inner(self):
        self.skipTest("class")


class Assigned(unittest.TestCase):
    def test_inner(self):
        self.skipTest("class")


Assigned = configured(debug=True)(Assigned)


def original():
    pass


@functools.wraps(original)
def test_metadata_decorated():
    pytest.skip("metadata")


def test_metadata_assigned():
    pytest.skip("metadata")


test_metadata_assigned = functools.wraps(original)(test_metadata_assigned)


def test_branch():
    pytest.skip("inner")


if os.getenv("OFFLINE"):
    test_branch = deco(test_branch)


def test_expression():
    pytest.skip("inner")


test_expression = deco(test_expression) if os.getenv("OFFLINE") else test_expression


def test_multiple():
    pytest.skip("inner")


test_multiple = choose(test_multiple, test_decorated)


def test_chosen():
    pytest.skip("inner")


test_chosen = (deco if os.getenv("OFFLINE") else configured())(test_chosen)
test_second = deco(test_decorated)
