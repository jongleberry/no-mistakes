import pytest
from unittest import SkipTest as Deferred

class TestOuter:
    class TestInner:
        @pytest.mark.skip(reason="offline")
        def test_first(self):
            assert active()

        def test_second(self):
            assert active()

        class TestDeep:
            def test_remote(self):
                pytest.skip("maintenance")

    class TestHidden:
        __test__ = False
        def test_unused(self):
            pytest.skip("not collected")

    class TestConstructor:
        def __init__(self):
            pass

        def test_unused(self):
            pytest.skip("not collected")

    class Helper:
        class TestHidden:
            def test_unused(self):
                pytest.skip("not collected")

@pytest.mark.parametrize("number", [1, 2])
class TestMatrix:
    class TestInner:
        def test_a(self, number):
            assert number

        def test_b(self, number):
            assert number

@pytest.mark.skip(reason="group")
class TestMarked:
    class TestChild:
        def test_group(self):
            assert live()

def test_offline():
    raise Deferred("service down")

class TestPlain:
    def test_guarded(self):
        if offline:
            raise Deferred

    def test_shadow(self, Deferred):
        raise Deferred("application")

@pytest.mark.skipif(False, False, reason="active")
def test_live():
    if False:
        raise Deferred("unreachable")
    assert reachable()
