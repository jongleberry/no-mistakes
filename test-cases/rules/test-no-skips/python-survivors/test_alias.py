import pytest

def helper(): pass

def wrap(fn): return fn

test_b = wrap(helper)
test_c = pytest.mark.skip(test_b)
test_b = None

test_other = wrap(helper)
middle = test_other
test_final = pytest.mark.skip(middle)
del test_other

test_control = wrap(helper)
test_kept = pytest.mark.skip(test_control)

test_removed = wrap(helper)
gone = test_removed
del test_removed
