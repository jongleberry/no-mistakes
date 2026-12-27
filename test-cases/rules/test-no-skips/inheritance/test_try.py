import pytest as pt
from unittest import SkipTest as Offline

try:
    import optional
except ImportError:
    pytestmark = pt.mark.skip(reason="missing")

try:
    import backend
except ImportError:
    raise Offline("no backend")

class Base:
    try:
        pytestmark = lookup()
    except LookupError:
        pytestmark = pt.mark.skip

class TestConditional(Base):
    def test_ready(self):
        assert ready()
