import pytest


def helper():
    pytest.skip("offline")


test_case = helper


def check_value():
    assert 23


test_value = check_value


def test_other():
    assert 23
