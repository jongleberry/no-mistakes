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
        pytest.skip("direct-def-try")

    def setUp(self):
        pytest.skip("direct-def-try")


class TestDirectMethods(DirectMethods, unittest.TestCase):
    try:
        def test_target(self):
            assert 161 == 161
        def setUp(self):
            assert 162 == 162
    except NameError:
        pass

class DeepMethodsGrand:
    def test_target(self):
        pytest.skip("deep-methods-def-try")

    def setUp(self):
        pytest.skip("deep-methods-def-try")


class DeepMethodsBase(DeepMethodsGrand):
    pass


class TestDeepMethods(DeepMethodsBase, unittest.TestCase):
    try:
        def test_target(self):
            assert 171 == 171
        def setUp(self):
            assert 172 == 172
    except NameError:
        pass

class DirectNestedBase:
    class TestNested:
        def test_inner(self):
            pytest.skip("direct-nested-def-try")


class TestDirectNested(DirectNestedBase):
    try:
        class TestNested:
            pass
    except NameError:
        pass

class DeepNestedGrand:
    class TestNested:
        def test_inner(self):
            pytest.skip("deep-nested-def-try")


class DeepNestedBase(DeepNestedGrand):
    pass


class TestDeepNested(DeepNestedBase):
    try:
        class TestNested:
            pass
    except NameError:
        pass
