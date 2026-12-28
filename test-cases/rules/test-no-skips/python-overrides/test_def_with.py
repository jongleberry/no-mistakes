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
        pytest.skip("direct-def-with")

    def setUp(self):
        pytest.skip("direct-def-with")


class TestDirectMethods(DirectMethods, unittest.TestCase):
    with context():
        def test_target(self):
            assert 241 == 241
        def setUp(self):
            assert 242 == 242

class DeepMethodsGrand:
    def test_target(self):
        pytest.skip("deep-methods-def-with")

    def setUp(self):
        pytest.skip("deep-methods-def-with")


class DeepMethodsBase(DeepMethodsGrand):
    pass


class TestDeepMethods(DeepMethodsBase, unittest.TestCase):
    with context():
        def test_target(self):
            assert 251 == 251
        def setUp(self):
            assert 252 == 252

class DirectNestedBase:
    class TestNested:
        def test_inner(self):
            pytest.skip("direct-nested-def-with")


class TestDirectNested(DirectNestedBase):
    with context():
        class TestNested:
            pass

class DeepNestedGrand:
    class TestNested:
        def test_inner(self):
            pytest.skip("deep-nested-def-with")


class DeepNestedBase(DeepNestedGrand):
    pass


class TestDeepNested(DeepNestedBase):
    with context():
        class TestNested:
            pass
