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
        pytest.skip("direct-pair-for")

    def setUp(self):
        pytest.skip("direct-pair-for")


class TestDirectMethods(DirectMethods, unittest.TestCase):
    for item in ITEMS:
        if FLAG:
            test_target = None
        if OTHER:
            test_target = None
        if FLAG:
            setUp = None
        if OTHER:
            setUp = None

class DeepMethodsGrand:
    def test_target(self):
        pytest.skip("deep-methods-pair-for")

    def setUp(self):
        pytest.skip("deep-methods-pair-for")


class DeepMethodsBase(DeepMethodsGrand):
    pass


class TestDeepMethods(DeepMethodsBase, unittest.TestCase):
    for item in ITEMS:
        if FLAG:
            test_target = None
        if OTHER:
            test_target = None
        if FLAG:
            setUp = None
        if OTHER:
            setUp = None

class DirectNestedBase:
    class TestNested:
        def test_inner(self):
            pytest.skip("direct-nested-pair-for")


class TestDirectNested(DirectNestedBase):
    for item in ITEMS:
        if FLAG:
            TestNested = None
        if OTHER:
            TestNested = None

class DeepNestedGrand:
    class TestNested:
        def test_inner(self):
            pytest.skip("deep-nested-pair-for")


class DeepNestedBase(DeepNestedGrand):
    pass


class TestDeepNested(DeepNestedBase):
    for item in ITEMS:
        if FLAG:
            TestNested = None
        if OTHER:
            TestNested = None
