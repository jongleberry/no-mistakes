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
        pytest.skip("direct-del-try_else")

    def setUp(self):
        pytest.skip("direct-del-try_else")


class TestDirectMethods(DirectMethods, unittest.TestCase):
    def test_target(self):
        assert 1621 == 1621

    def setUp(self):
        assert 1622 == 1622

    try:
        load()
    except NameError:
        pass
    else:
        del test_target
        del setUp

class DeepMethodsGrand:
    def test_target(self):
        pytest.skip("deep-methods-del-try_else")

    def setUp(self):
        pytest.skip("deep-methods-del-try_else")


class DeepMethodsBase(DeepMethodsGrand):
    pass


class TestDeepMethods(DeepMethodsBase, unittest.TestCase):
    def test_target(self):
        assert 1631 == 1631

    def setUp(self):
        assert 1632 == 1632

    try:
        load()
    except NameError:
        pass
    else:
        del test_target
        del setUp

class DirectNestedBase:
    class TestNested:
        def test_inner(self):
            pytest.skip("direct-nested-del-try_else")


class TestDirectNested(DirectNestedBase):
    class TestNested:
        pass

    try:
        load()
    except NameError:
        pass
    else:
        del TestNested

class DeepNestedGrand:
    class TestNested:
        def test_inner(self):
            pytest.skip("deep-nested-del-try_else")


class DeepNestedBase(DeepNestedGrand):
    pass


class TestDeepNested(DeepNestedBase):
    class TestNested:
        pass

    try:
        load()
    except NameError:
        pass
    else:
        del TestNested
