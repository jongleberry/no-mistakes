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
        pytest.skip("direct-none-with")

    def setUp(self):
        pytest.skip("direct-none-with")


class TestDirectMethods(DirectMethods, unittest.TestCase):
    with context():
        test_target = None
        setUp = None

class DeepMethodsGrand:
    def test_target(self):
        pytest.skip("deep-methods-none-with")

    def setUp(self):
        pytest.skip("deep-methods-none-with")


class DeepMethodsBase(DeepMethodsGrand):
    pass


class TestDeepMethods(DeepMethodsBase, unittest.TestCase):
    with context():
        test_target = None
        setUp = None

class DirectNestedBase:
    class TestNested:
        def test_inner(self):
            pytest.skip("direct-nested-none-with")


class TestDirectNested(DirectNestedBase):
    with context():
        TestNested = None

class DeepNestedGrand:
    class TestNested:
        def test_inner(self):
            pytest.skip("deep-nested-none-with")


class DeepNestedBase(DeepNestedGrand):
    pass


class TestDeepNested(DeepNestedBase):
    with context():
        TestNested = None
