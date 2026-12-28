import pytest
import unittest

class Base:
    def test_old(self): pytest.skip("replaced")
    def test_old(self): assert active()
    def test_new(self): assert inactive()
    @pytest.mark.skip
    def test_new(self): assert active()
    def setup_method(self): pytest.skip("stale")
    def setup_method(self): pass
    def teardown_method(self): pass
    def teardown_method(self): pytest.skip("last")

class TestChild(Base):
    def helper(self): pytest.skip("helper")

class Unit(unittest.TestCase):
    def setUp(self): self.skipTest("stale")
    def setUp(self): pass
    def tearDown(self): pass
    def tearDown(self): self.skipTest("last")

class TestAssignments:
    def test_hidden(self): pytest.skip("hidden")
    test_hidden = None
    test_visible = None
    def test_visible(self): pytest.skip("visible")

class TestMaybe:
    def test_unknown(self): pytest.skip("uncertain")
    if enabled:
        def test_unknown(self): assert alternate()
    def test_known(self): pytest.skip("known")

class TestReplacement(Base):
    def test_new(self): pytest.skip("overwritten")
    def test_new(self): assert child()
    def teardown_method(self): pytest.skip("replaced")
    def teardown_method(self): pass

if enabled:
    class Support:
        def test_inherited(self): pytest.skip("inherited")
    class TestInherited(Support):
        def helper(self): pytest.skip("ignored")

class TestGuarded:
    if enabled:
        def setup_method(self): pytest.skip("setup")
        def helper(self): pytest.skip("ignored")
    def test_ready(self): assert ready_now()

class TestOneBranch:
    if enabled:
        def test_last(self): pytest.skip("stale guarded")
        def test_last(self): assert fresh()
        def test_other(self): pytest.skip("guarded")
