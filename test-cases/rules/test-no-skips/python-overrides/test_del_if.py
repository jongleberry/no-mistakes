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
        pytest.skip("direct-del-if")

    def setUp(self):
        pytest.skip("direct-del-if")


class TestDirectMethods(DirectMethods, unittest.TestCase):
    def test_target(self):
        assert 1461 == 1461

    def setUp(self):
        assert 1462 == 1462

    if FLAG:
        del test_target
        del setUp

class DeepMethodsGrand:
    def test_target(self):
        pytest.skip("deep-methods-del-if")

    def setUp(self):
        pytest.skip("deep-methods-del-if")


class DeepMethodsBase(DeepMethodsGrand):
    pass


class TestDeepMethods(DeepMethodsBase, unittest.TestCase):
    def test_target(self):
        assert 1471 == 1471

    def setUp(self):
        assert 1472 == 1472

    if FLAG:
        del test_target
        del setUp

class DirectNestedBase:
    class TestNested:
        def test_inner(self):
            pytest.skip("direct-nested-del-if")


class TestDirectNested(DirectNestedBase):
    class TestNested:
        pass

    if FLAG:
        del TestNested

class DeepNestedGrand:
    class TestNested:
        def test_inner(self):
            pytest.skip("deep-nested-del-if")


class DeepNestedBase(DeepNestedGrand):
    pass


class TestDeepNested(DeepNestedBase):
    class TestNested:
        pass

    if FLAG:
        del TestNested
