import pytest

class TestMethods:
    def test_a(self): pytest.skip("method")
    test_a: object = wrap(test_a)
    def test_copy(self): pytest.skip("method")

    def test_removed(self): pytest.skip("removed")
    test_removed = None

    def test_one(self): pytest.skip("one")
    if CI:
        def test_one(self): pass

    if CI:
        def test_both(self): pytest.skip("both")
    else:
        def test_both(self): pass

    try:
        def test_try(self): pytest.skip("try")
    except ImportError:
        def test_try(self): pass

    try:
        TestData = "local"
    except ImportError:
        TestData = "ci"
