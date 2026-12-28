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
        pytest.skip("direct-def-while")

    def setUp(self):
        pytest.skip("direct-def-while")


class TestDirectMethods(DirectMethods, unittest.TestCase):
    while FLAG:
        def test_target(self):
            assert 321 == 321
        def setUp(self):
            assert 322 == 322
        break

class DeepMethodsGrand:
    def test_target(self):
        pytest.skip("deep-methods-def-while")

    def setUp(self):
        pytest.skip("deep-methods-def-while")


class DeepMethodsBase(DeepMethodsGrand):
    pass


class TestDeepMethods(DeepMethodsBase, unittest.TestCase):
    while FLAG:
        def test_target(self):
            assert 331 == 331
        def setUp(self):
            assert 332 == 332
        break

class DirectNestedBase:
    class TestNested:
        def test_inner(self):
            pytest.skip("direct-nested-def-while")


class TestDirectNested(DirectNestedBase):
    while FLAG:
        class TestNested:
            pass
        break

class DeepNestedGrand:
    class TestNested:
        def test_inner(self):
            pytest.skip("deep-nested-def-while")


class DeepNestedBase(DeepNestedGrand):
    pass


class TestDeepNested(DeepNestedBase):
    while FLAG:
        class TestNested:
            pass
        break
