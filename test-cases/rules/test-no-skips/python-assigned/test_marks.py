import pytest as pt
from pytest import mark as m
from unittest import TestCase, skip as disabled


def test_a():
    assert 2 + 2 == 4


test_b = m.skip(test_a)


def test_copy():
    assert 2 + 2 == 4


test_copy = pt.mark.slow(m.skip(reason="offline")(test_copy))


class TestMethods:
    def test_enabled(self):
        assert 3 + 3 == 6

    test_enabled = m.skipif(False, reason="offline")(test_enabled)

    def test_disabled(self):
        assert 3 + 3 == 6

    test_disabled: object = m.skipif(True, reason="offline")(test_disabled)


class MyTests(TestCase):
    def test_one(self):
        assert 4 + 4 == 8

    def test_two(self):
        assert 4 + 4 == 8


MyTests = disabled("offline")(MyTests)


def test_original():
    pass


test_wrapper = disabled("offline")(test_original)


def test_param(value):
    assert value


test_param = m.parametrize("value", [1])(test_param)


value = 1


def test_plain():
    assert value


def test_retained():
    pass


test_deleted = pt.mark.skip(test_retained)
del test_deleted


def test_runnable():
    pass


test_removed = disabled("offline")(test_runnable)
del test_removed


class Base:
    def test_inherited(self):
        pass


Base = m.skip(Base)


class TestChild(Base):
    pass


def test_indirect_name():
    pass


keep = m.skip(test_indirect_name)


def test_aliased():
    pass


offline = m.skip(reason="offline")
test_aliased = offline(test_aliased)


def test_constant():
    pass


test_constant = m.skip(test_constant) if True else test_constant
