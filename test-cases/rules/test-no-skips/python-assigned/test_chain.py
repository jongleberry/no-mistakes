import pytest


def test_a():
    pass


helper = test_b = pytest.mark.skip(test_a)
del test_a


@pytest.mark.skip
def test_control():
    pass


def test_removed():
    pass


keep = test_temporary = pytest.mark.skip(test_removed)
del test_temporary, test_removed
