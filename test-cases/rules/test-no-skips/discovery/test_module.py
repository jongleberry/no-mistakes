import pytest

disabled = pytest.mark.skip(reason="module")
pytestmark = disabled

def test_module():
    assert available()
