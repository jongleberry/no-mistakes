import pytest
from shared import check_case, choose


def unused():
    assert 7


unused = pytest.mark.skip(unused)
test_removed = pytest.mark.slow(unused)
test_removed = None
test_import = pytest.mark.skip(check_case)
test_import = None
test_choice = choose(unused, unused)
test_choice = 1
test_count = len([1, 2])
test_result = unused()


def enabled():
    assert 9


test_rebound = pytest.mark.skip(unused)
test_rebound = enabled
test_conditional = pytest.mark.skipif(False, reason="on")(enabled)
