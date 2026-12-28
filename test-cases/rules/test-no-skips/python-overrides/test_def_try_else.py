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
        pytest.skip("direct-def-try_else")

    def setUp(self):
        pytest.skip("direct-def-try_else")


class TestDirectMethods(DirectMethods, unittest.TestCase):
    try:
        load()
    except NameError:
        pass
    else:
        def test_target(self):
            assert 201 == 201
        def setUp(self):
            assert 202 == 202

class DeepMethodsGrand:
    def test_target(self):
        pytest.skip("deep-methods-def-try_else")

    def setUp(self):
        pytest.skip("deep-methods-def-try_else")


class DeepMethodsBase(DeepMethodsGrand):
    pass


class TestDeepMethods(DeepMethodsBase, unittest.TestCase):
    try:
        load()
    except NameError:
        pass
    else:
        def test_target(self):
            assert 211 == 211
        def setUp(self):
            assert 212 == 212

class DirectNestedBase:
    class TestNested:
        def test_inner(self):
            pytest.skip("direct-nested-def-try_else")


class TestDirectNested(DirectNestedBase):
    try:
        load()
    except NameError:
        pass
    else:
        class TestNested:
            pass

class DeepNestedGrand:
    class TestNested:
        def test_inner(self):
            pytest.skip("deep-nested-def-try_else")


class DeepNestedBase(DeepNestedGrand):
    pass


class TestDeepNested(DeepNestedBase):
    try:
        load()
    except NameError:
        pass
    else:
        class TestNested:
            pass
