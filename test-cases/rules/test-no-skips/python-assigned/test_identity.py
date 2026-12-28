import pytest
from proj import deco
from pytest import fixture


@fixture
def test_resource():
    pytest.skip("identity")


fixture = None
test_resource = deco(test_resource)


def test_first():
    pytest.skip("identity")


test_first = test_alias = deco(test_first)


def test_last():
    pytest.skip("identity")


test_other = test_last = deco(test_last)


def test_control():
    pytest.skip("identity")
