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
        pytest.skip("direct-del-try")

    def setUp(self):
        pytest.skip("direct-del-try")


class TestDirectMethods(DirectMethods, unittest.TestCase):
    def test_target(self):
        assert 1581 == 1581

    def setUp(self):
        assert 1582 == 1582

    try:
        del test_target
        del setUp
    except NameError:
        pass

class DeepMethodsGrand:
    def test_target(self):
        pytest.skip("deep-methods-del-try")

    def setUp(self):
        pytest.skip("deep-methods-del-try")


class DeepMethodsBase(DeepMethodsGrand):
    pass


class TestDeepMethods(DeepMethodsBase, unittest.TestCase):
    def test_target(self):
        assert 1591 == 1591

    def setUp(self):
        assert 1592 == 1592

    try:
        del test_target
        del setUp
    except NameError:
        pass

class DirectNestedBase:
    class TestNested:
        def test_inner(self):
            pytest.skip("direct-nested-del-try")


class TestDirectNested(DirectNestedBase):
    class TestNested:
        pass

    try:
        del TestNested
    except NameError:
        pass

class DeepNestedGrand:
    class TestNested:
        def test_inner(self):
            pytest.skip("deep-nested-del-try")


class DeepNestedBase(DeepNestedGrand):
    pass


class TestDeepNested(DeepNestedBase):
    class TestNested:
        pass

    try:
        del TestNested
    except NameError:
        pass
