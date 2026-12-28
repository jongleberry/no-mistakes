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
        pytest.skip("direct-def-match_open")

    def setUp(self):
        pytest.skip("direct-def-match_open")


class TestDirectMethods(DirectMethods, unittest.TestCase):
    match SUBJECT:
        case 0:
            def test_target(self):
                assert 401 == 401
            def setUp(self):
                assert 402 == 402
        case 1:
            def test_target(self):
                assert 401 == 401
            def setUp(self):
                assert 402 == 402

class DeepMethodsGrand:
    def test_target(self):
        pytest.skip("deep-methods-def-match_open")

    def setUp(self):
        pytest.skip("deep-methods-def-match_open")


class DeepMethodsBase(DeepMethodsGrand):
    pass


class TestDeepMethods(DeepMethodsBase, unittest.TestCase):
    match SUBJECT:
        case 0:
            def test_target(self):
                assert 411 == 411
            def setUp(self):
                assert 412 == 412
        case 1:
            def test_target(self):
                assert 411 == 411
            def setUp(self):
                assert 412 == 412

class DirectNestedBase:
    class TestNested:
        def test_inner(self):
            pytest.skip("direct-nested-def-match_open")


class TestDirectNested(DirectNestedBase):
    match SUBJECT:
        case 0:
            class TestNested:
                pass
        case 1:
            class TestNested:
                pass

class DeepNestedGrand:
    class TestNested:
        def test_inner(self):
            pytest.skip("deep-nested-def-match_open")


class DeepNestedBase(DeepNestedGrand):
    pass


class TestDeepNested(DeepNestedBase):
    match SUBJECT:
        case 0:
            class TestNested:
                pass
        case 1:
            class TestNested:
                pass
