from ..pricing import total


def test_inner():
    assert total([1]) == 1
