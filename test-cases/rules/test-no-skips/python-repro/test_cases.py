import pytest

if enabled:
    @pytest.mark.skip
    def test_nested(): assert ready()
    def test_copy(): assert ready()
    def helper(): pytest.skip("helper")

class TestMethods:
    def test_active(self): pytest.skip("stale")
    def test_active(self): assert active()
    def test_disabled(self): assert disabled()
    def test_disabled(self): pytest.skip("last")

def test_literal():
    if True:
        pytest.skip("always")

def test_dead():
    while False:
        pytest.skip("never")
    assert done()
