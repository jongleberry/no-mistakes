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
        pytest.skip("direct-none-try")

    def setUp(self):
        pytest.skip("direct-none-try")


class TestDirectMethods(DirectMethods, unittest.TestCase):
    try:
        test_target = None
        setUp = None
    except NameError:
        pass

class DeepMethodsGrand:
    def test_target(self):
        pytest.skip("deep-methods-none-try")

    def setUp(self):
        pytest.skip("deep-methods-none-try")


class DeepMethodsBase(DeepMethodsGrand):
    pass


class TestDeepMethods(DeepMethodsBase, unittest.TestCase):
    try:
        test_target = None
        setUp = None
    except NameError:
        pass

class DirectNestedBase:
    class TestNested:
        def test_inner(self):
            pytest.skip("direct-nested-none-try")


class TestDirectNested(DirectNestedBase):
    try:
        TestNested = None
    except NameError:
        pass

class DeepNestedGrand:
    class TestNested:
        def test_inner(self):
            pytest.skip("deep-nested-none-try")


class DeepNestedBase(DeepNestedGrand):
    pass


class TestDeepNested(DeepNestedBase):
    try:
        TestNested = None
    except NameError:
        pass
