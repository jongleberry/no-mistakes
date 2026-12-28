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
        pytest.skip("direct-def-for")

    def setUp(self):
        pytest.skip("direct-def-for")


class TestDirectMethods(DirectMethods, unittest.TestCase):
    for item in ITEMS:
        def test_target(self):
            assert 281 == 281
        def setUp(self):
            assert 282 == 282

class DeepMethodsGrand:
    def test_target(self):
        pytest.skip("deep-methods-def-for")

    def setUp(self):
        pytest.skip("deep-methods-def-for")


class DeepMethodsBase(DeepMethodsGrand):
    pass


class TestDeepMethods(DeepMethodsBase, unittest.TestCase):
    for item in ITEMS:
        def test_target(self):
            assert 291 == 291
        def setUp(self):
            assert 292 == 292

class DirectNestedBase:
    class TestNested:
        def test_inner(self):
            pytest.skip("direct-nested-def-for")


class TestDirectNested(DirectNestedBase):
    for item in ITEMS:
        class TestNested:
            pass

class DeepNestedGrand:
    class TestNested:
        def test_inner(self):
            pytest.skip("deep-nested-def-for")


class DeepNestedBase(DeepNestedGrand):
    pass


class TestDeepNested(DeepNestedBase):
    for item in ITEMS:
        class TestNested:
            pass
