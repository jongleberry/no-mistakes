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
        pytest.skip("direct-def-elif")

    def setUp(self):
        pytest.skip("direct-def-elif")


class TestDirectMethods(DirectMethods, unittest.TestCase):
    if FLAG:
        pass
    elif OTHER:
        def test_target(self):
            assert 121 == 121
        def setUp(self):
            assert 122 == 122

class DeepMethodsGrand:
    def test_target(self):
        pytest.skip("deep-methods-def-elif")

    def setUp(self):
        pytest.skip("deep-methods-def-elif")


class DeepMethodsBase(DeepMethodsGrand):
    pass


class TestDeepMethods(DeepMethodsBase, unittest.TestCase):
    if FLAG:
        pass
    elif OTHER:
        def test_target(self):
            assert 131 == 131
        def setUp(self):
            assert 132 == 132

class DirectNestedBase:
    class TestNested:
        def test_inner(self):
            pytest.skip("direct-nested-def-elif")


class TestDirectNested(DirectNestedBase):
    if FLAG:
        pass
    elif OTHER:
        class TestNested:
            pass

class DeepNestedGrand:
    class TestNested:
        def test_inner(self):
            pytest.skip("deep-nested-def-elif")


class DeepNestedBase(DeepNestedGrand):
    pass


class TestDeepNested(DeepNestedBase):
    if FLAG:
        pass
    elif OTHER:
        class TestNested:
            pass
