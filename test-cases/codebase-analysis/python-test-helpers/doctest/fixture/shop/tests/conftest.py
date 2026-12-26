import pytest


def rounded(value):
    """
    >>> rounded(1.21)
    1
    """
    return round(value)


@pytest.fixture
def rate():
    return rounded(1.21)
