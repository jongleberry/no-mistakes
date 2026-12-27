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
        pytest.skip("direct-none-for")

    def setUp(self):
        pytest.skip("direct-none-for")


class TestDirectMethods(DirectMethods, unittest.TestCase):
    for item in ITEMS:
        test_target = None
        setUp = None

class DeepMethodsGrand:
    def test_target(self):
        pytest.skip("deep-methods-none-for")

    def setUp(self):
        pytest.skip("deep-methods-none-for")


class DeepMethodsBase(DeepMethodsGrand):
    pass


class TestDeepMethods(DeepMethodsBase, unittest.TestCase):
    for item in ITEMS:
        test_target = None
        setUp = None

class DirectNestedBase:
    class TestNested:
        def test_inner(self):
            pytest.skip("direct-nested-none-for")


class TestDirectNested(DirectNestedBase):
    for item in ITEMS:
        TestNested = None

class DeepNestedGrand:
    class TestNested:
        def test_inner(self):
            pytest.skip("deep-nested-none-for")


class DeepNestedBase(DeepNestedGrand):
    pass


class TestDeepNested(DeepNestedBase):
    for item in ITEMS:
        TestNested = None
