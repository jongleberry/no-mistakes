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
        pytest.skip("direct-def-if_else")

    def setUp(self):
        pytest.skip("direct-def-if_else")


class TestDirectMethods(DirectMethods, unittest.TestCase):
    if FLAG:
        def test_target(self):
            assert 81 == 81
        def setUp(self):
            assert 82 == 82
    else:
        def test_target(self):
            assert 81 == 81
        def setUp(self):
            assert 82 == 82

class DeepMethodsGrand:
    def test_target(self):
        pytest.skip("deep-methods-def-if_else")

    def setUp(self):
        pytest.skip("deep-methods-def-if_else")


class DeepMethodsBase(DeepMethodsGrand):
    pass


class TestDeepMethods(DeepMethodsBase, unittest.TestCase):
    if FLAG:
        def test_target(self):
            assert 91 == 91
        def setUp(self):
            assert 92 == 92
    else:
        def test_target(self):
            assert 91 == 91
        def setUp(self):
            assert 92 == 92

class DirectNestedBase:
    class TestNested:
        def test_inner(self):
            pytest.skip("direct-nested-def-if_else")


class TestDirectNested(DirectNestedBase):
    if FLAG:
        class TestNested:
            pass
    else:
        class TestNested:
            pass

class DeepNestedGrand:
    class TestNested:
        def test_inner(self):
            pytest.skip("deep-nested-def-if_else")


class DeepNestedBase(DeepNestedGrand):
    pass


class TestDeepNested(DeepNestedBase):
    if FLAG:
        class TestNested:
            pass
    else:
        class TestNested:
            pass
