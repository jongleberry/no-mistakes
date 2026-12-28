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
        pytest.skip("direct-call-if_else")

    def setUp(self):
        pytest.skip("direct-call-if_else")


class TestDirectMethods(DirectMethods, unittest.TestCase):
    if FLAG:
        test_target = load()
        setUp = load()
    else:
        test_target = load()
        setUp = load()

class DeepMethodsGrand:
    def test_target(self):
        pytest.skip("deep-methods-call-if_else")

    def setUp(self):
        pytest.skip("deep-methods-call-if_else")


class DeepMethodsBase(DeepMethodsGrand):
    pass


class TestDeepMethods(DeepMethodsBase, unittest.TestCase):
    if FLAG:
        test_target = load()
        setUp = load()
    else:
        test_target = load()
        setUp = load()

class DirectNestedBase:
    class TestNested:
        def test_inner(self):
            pytest.skip("direct-nested-call-if_else")


class TestDirectNested(DirectNestedBase):
    if FLAG:
        TestNested = load()
    else:
        TestNested = load()

class DeepNestedGrand:
    class TestNested:
        def test_inner(self):
            pytest.skip("deep-nested-call-if_else")


class DeepNestedBase(DeepNestedGrand):
    pass


class TestDeepNested(DeepNestedBase):
    if FLAG:
        TestNested = load()
    else:
        TestNested = load()
