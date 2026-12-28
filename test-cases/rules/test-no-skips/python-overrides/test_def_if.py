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
        pytest.skip("direct-def-if")

    def setUp(self):
        pytest.skip("direct-def-if")


class TestDirectMethods(DirectMethods, unittest.TestCase):
    if FLAG:
        def test_target(self):
            assert 41 == 41
        def setUp(self):
            assert 42 == 42

class DeepMethodsGrand:
    def test_target(self):
        pytest.skip("deep-methods-def-if")

    def setUp(self):
        pytest.skip("deep-methods-def-if")


class DeepMethodsBase(DeepMethodsGrand):
    pass


class TestDeepMethods(DeepMethodsBase, unittest.TestCase):
    if FLAG:
        def test_target(self):
            assert 51 == 51
        def setUp(self):
            assert 52 == 52

class DirectNestedBase:
    class TestNested:
        def test_inner(self):
            pytest.skip("direct-nested-def-if")


class TestDirectNested(DirectNestedBase):
    if FLAG:
        class TestNested:
            pass

class DeepNestedGrand:
    class TestNested:
        def test_inner(self):
            pytest.skip("deep-nested-def-if")


class DeepNestedBase(DeepNestedGrand):
    pass


class TestDeepNested(DeepNestedBase):
    if FLAG:
        class TestNested:
            pass
