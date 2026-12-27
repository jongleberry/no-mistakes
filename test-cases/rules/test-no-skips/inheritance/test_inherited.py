import pytest
import unittest

@pytest.mark.skip
class Unrelated:
    def test_unused(self):
        pytest.skip("unused")

offline = pytest.mark.skip(reason="maintenance")

@offline
class Base:
    def setup_method(self):
        pytest.skip("base setup")

    def test_first(self):
        assert available()

    def test_second(self):
        assert available()

    @pytest.mark.skip(reason="method")
    def test_service(self):
        assert service()

class Intermediate(Base):
    pass

class TestService(Intermediate):
    def test_direct(self):
        assert running()

class TestOther(Base):
    pass

class Shared:
    def setUp(self):
        self.skipTest("shared setup")

    def test_shared(self):
        self.skipTest("mixin test")

class Cases(Shared, unittest.TestCase):
    pass

class Marked:
    pytestmark = pytest.mark.xfail(run=False)

class TestMarked(Marked):
    def test_feature(self):
        assert feature()

@pytest.mark.parametrize("value", [1, 2])
class Matrix:
    pass

class TestMatrix(Matrix):
    def test_left(self, value):
        assert value

    def test_right(self, value):
        assert value

class Hidden:
    __test__ = False
    def test_hidden(self):
        pytest.skip("hidden")

class TestHidden(Hidden):
    def test_unused(self):
        pytest.skip("still hidden")

class TestRestored(Hidden):
    __test__ = True

class Constructor:
    def __init__(self):
        pass

class TestConstructor(Constructor):
    def test_ignored(self):
        pytest.skip("constructor")

class Ancestor:
    def test_overridden(self):
        pytest.skip("shadowed")

    def teardown_method(self):
        pytest.skip("shadowed hook")

class Left(Ancestor):
    pass

class Right(Ancestor):
    def test_overridden(self):
        assert ready()

    def teardown_method(self):
        cleanup()

class TestDiamond(Left, Right):
    pass

class TestReplacement(Ancestor):
    test_overridden = None
    teardown_method = None

class Factory:
    def __new__(cls):
        return super().__new__(cls)

class TestFactory(Factory):
    def test_ignored(self):
        pytest.skip("factory")

class Values:
    pytestmark = pytest.mark.parametrize("n", [0, 1])

class TestValues(Values):
    def test_a(self, n):
        assert n

    def test_b(self, n):
        assert n

@unittest.skipUnless(online, "offline")
def test_online():
    assert online
