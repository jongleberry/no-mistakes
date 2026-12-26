from ..cart import make


def test_make():
    assert make([1]) == [1]
