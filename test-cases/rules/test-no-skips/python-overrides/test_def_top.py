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
        pytest.skip("direct-def-top")

    def setUp(self):
        pytest.skip("direct-def-top")


class TestDirectMethods(DirectMethods, unittest.TestCase):
    def test_target(self):
        assert 1 == 1
    def setUp(self):
        assert 2 == 2

class DeepMethodsGrand:
    def test_target(self):
        pytest.skip("deep-methods-def-top")

    def setUp(self):
        pytest.skip("deep-methods-def-top")


class DeepMethodsBase(DeepMethodsGrand):
    pass


class TestDeepMethods(DeepMethodsBase, unittest.TestCase):
    def test_target(self):
        assert 11 == 11
    def setUp(self):
        assert 12 == 12

class DirectNestedBase:
    class TestNested:
        def test_inner(self):
            pytest.skip("direct-nested-def-top")


class TestDirectNested(DirectNestedBase):
    class TestNested:
        pass

class DeepNestedGrand:
    class TestNested:
        def test_inner(self):
            pytest.skip("deep-nested-def-top")


class DeepNestedBase(DeepNestedGrand):
    pass


class TestDeepNested(DeepNestedBase):
    class TestNested:
        pass
