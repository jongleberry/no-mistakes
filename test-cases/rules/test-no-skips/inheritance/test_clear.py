import pytest

try:
    pytestmark = pytest.mark.skip
except Exception:
    pytestmark = []
pytestmark = []

class TestEnabled:
    if False:
        pytestmark = pytest.mark.skip

    def test_live(self):
        assert cleared()
