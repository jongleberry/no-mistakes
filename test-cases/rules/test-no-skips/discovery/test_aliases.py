import pytest as pt
import unittest as ut

requires_network = pt.mark.skipif(offline, reason="network")
disabled = pt.mark.skip
also_disabled = disabled
pending = pt.mark.xfail(condition=broken)
skip_class = ut.skip("maintenance")
enabled = ut.skipUnless(True, "active")
reassigned = disabled
reassigned = pt.mark.fast
ambiguous = disabled if offline else pt.mark.fast

@requires_network
def test_network():
    assert online()

@pending
def test_pending():
    assert pending_work()

@skip_class
class Service(ut.TestCase):
    def test_service(self):
        assert service()

class TestMarked:
    pytestmark = [also_disabled]
    def test_marked(self):
        assert marked()

@ambiguous
def test_uncertain():
    assert possible()

@enabled
@reassigned
@pt.mark.skipif(False, reason="enabled")
@ut.skipIf(False, "enabled")
def test_enabled():
    assert enabled_now()

def test_optional():
    pt.importorskip("optional")

class TestDynamic:
    pytestmark = choose_mark()
    def test_dynamic(self):
        assert dynamic()

if online:
    maybe = pt.mark.fast
else:
    maybe = disabled

@maybe
def test_branch():
    assert branch()

@wrap(disabled)
def test_wrapper():
    assert wrapped()

class TestScoped:
    local: object = disabled
    pytestmark = local
    def test_scoped(self):
        assert scoped()

class TestOuter:
    flag = ut.skipIf(offline, "offline")
    @flag
    class TestNested:
        def test_nested(self):
            assert nested()

@pt.mark.xfail(False)
def test_enabled_expected_failure():
    assert normal()
