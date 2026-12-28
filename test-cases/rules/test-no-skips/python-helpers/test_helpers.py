import pytest
from shared import check_case


@pytest.mark.skip
def test_control():
    assert 1


def helper():
    assert 2


helper = pytest.mark.skip(helper)
test_marked_helper = pytest.mark.slow(helper)


def first():
    pytest.skip("x")


def second():
    assert 3


def choose(a, b):
    return a


test_choice = choose(first, second)
test_alias = pytest.mark.skip(check_case)


def varied(value):
    assert value


varied = pytest.mark.parametrize("value", [1])(varied)
test_varied = pytest.mark.slow(varied)


value = 1


def test_plain():
    assert value


def test_duplicate_a():
    assert value > 0


def test_duplicate_b():
    assert value > 0
