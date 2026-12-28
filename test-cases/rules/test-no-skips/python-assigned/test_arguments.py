import os
import pytest
from proj import choose


def test_source():
    pass


def other():
    pass


def deco(fn, x):
    return fn


test_alias = choose(other, test_source)
test_b = deco(test_source, x=1)
test_keyword = deco(fn=test_source, x=1)
test_left = choose(test_source, other) if os.getenv("OFFLINE") else other
test_right = other if os.getenv("OFFLINE") else deco(fn=test_source, x=1)


@pytest.mark.skip
def test_control():
    pass
