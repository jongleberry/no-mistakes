import pytest
from helpers import add


def test_active():
    assert add(1, 2) == 3


@pytest.mark.skip(reason="pending")
def test_skipped():
    assert add(2, 2) == 4
