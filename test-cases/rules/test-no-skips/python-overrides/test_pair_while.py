import os
import unittest
import pytest

FLAG = os.environ.get("MATRIX_FLAG") == "1"
OTHER = os.environ.get("MATRIX_OTHER") == "1"
SUBJECT = int(os.environ.get("MATRIX_SUBJECT", "1"))
ITEMS = [1] if os.environ.get("MATRIX_ITEMS") == "1" else []


def replacement(self):
    pass


def load():
    if os.environ.get("MATRIX_LOAD") == "raise":
        raise NameError("matrix load")
    return replacement


class Context:
    def __enter__(self):
        return self

    def __exit__(self, *args):
        return False


def context():
    return Context()


class DirectMethods:
    def test_target(self):
        pytest.skip("direct-pair-while")

    def setUp(self):
        pytest.skip("direct-pair-while")


class TestDirectMethods(DirectMethods, unittest.TestCase):
    while FLAG:
        if FLAG:
            test_target = None
        if OTHER:
            test_target = None
        if FLAG:
            setUp = None
        if OTHER:
            setUp = None
        break

class DeepMethodsGrand:
    def test_target(self):
        pytest.skip("deep-methods-pair-while")

    def setUp(self):
        pytest.skip("deep-methods-pair-while")


class DeepMethodsBase(DeepMethodsGrand):
    pass


class TestDeepMethods(DeepMethodsBase, unittest.TestCase):
    while FLAG:
        if FLAG:
            test_target = None
        if OTHER:
            test_target = None
        if FLAG:
            setUp = None
        if OTHER:
            setUp = None
        break

class DirectNestedBase:
    class TestNested:
        def test_inner(self):
            pytest.skip("direct-nested-pair-while")


class TestDirectNested(DirectNestedBase):
    while FLAG:
        if FLAG:
            TestNested = None
        if OTHER:
            TestNested = None
        break

class DeepNestedGrand:
    class TestNested:
        def test_inner(self):
            pytest.skip("deep-nested-pair-while")


class DeepNestedBase(DeepNestedGrand):
    pass


class TestDeepNested(DeepNestedBase):
    while FLAG:
        if FLAG:
            TestNested = None
        if OTHER:
            TestNested = None
        break
