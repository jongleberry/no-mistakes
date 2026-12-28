import pytest

if False:
    def test_dead(): pytest.skip("dead")
elif True:
    def test_live(): pytest.skip("live")
else:
    def test_other(): pytest.skip("dead")

class TestLiteral:
    if 0:
        def test_zero(self): pytest.skip("zero")
    else:
        def test_one(self): pytest.skip("one")

def test_branches():
    if False:
        pytest.skip("never")
    elif False:
        pytest.skip("never either")
    elif True:
        pytest.skip("always")
    else:
        pytest.skip("unreachable")

def test_loop():
    while False:
        pytest.skip("dead loop")
    else:
        pytest.skip("live else")

def test_outer():
    if enabled:
        if True:
            pytest.skip("guarded")
        else:
            pytest.skip("never")

class TestMarks:
    if False:
        pytestmark = pytest.mark.skip
    elif True:
        pytestmark = pytest.mark.skip(reason="reachable")
    else:
        pytestmark = []
    def test_marked(self): assert marked()

def test_expressions():
    0 and pytest.skip("never")
    pytest.skip("always expression") if 1 else pytest.skip("dead expression")
