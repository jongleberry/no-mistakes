import pytest


def helper():
    pass


def wrap(fn):
    return fn


test_b = wrap(helper)
test_c = pytest.mark.skip(test_b)
del test_b

test_removed = wrap(helper)
test_copy = pytest.mark.skip(test_removed)
del test_removed
del test_copy
