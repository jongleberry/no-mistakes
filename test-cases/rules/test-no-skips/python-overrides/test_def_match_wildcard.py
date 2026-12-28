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
        pytest.skip("direct-def-match_wildcard")

    def setUp(self):
        pytest.skip("direct-def-match_wildcard")


class TestDirectMethods(DirectMethods, unittest.TestCase):
    match SUBJECT:
        case 0:
            def test_target(self):
                assert 361 == 361
            def setUp(self):
                assert 362 == 362
        case _:
            def test_target(self):
                assert 361 == 361
            def setUp(self):
                assert 362 == 362

class DeepMethodsGrand:
    def test_target(self):
        pytest.skip("deep-methods-def-match_wildcard")

    def setUp(self):
        pytest.skip("deep-methods-def-match_wildcard")


class DeepMethodsBase(DeepMethodsGrand):
    pass


class TestDeepMethods(DeepMethodsBase, unittest.TestCase):
    match SUBJECT:
        case 0:
            def test_target(self):
                assert 371 == 371
            def setUp(self):
                assert 372 == 372
        case _:
            def test_target(self):
                assert 371 == 371
            def setUp(self):
                assert 372 == 372

class DirectNestedBase:
    class TestNested:
        def test_inner(self):
            pytest.skip("direct-nested-def-match_wildcard")


class TestDirectNested(DirectNestedBase):
    match SUBJECT:
        case 0:
            class TestNested:
                pass
        case _:
            class TestNested:
                pass

class DeepNestedGrand:
    class TestNested:
        def test_inner(self):
            pytest.skip("deep-nested-def-match_wildcard")


class DeepNestedBase(DeepNestedGrand):
    pass


class TestDeepNested(DeepNestedBase):
    match SUBJECT:
        case 0:
            class TestNested:
                pass
        case _:
            class TestNested:
                pass
