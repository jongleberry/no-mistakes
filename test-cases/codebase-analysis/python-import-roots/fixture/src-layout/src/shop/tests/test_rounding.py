from ..pricing import total


def test_rounding():
    assert total([1]) == 1
