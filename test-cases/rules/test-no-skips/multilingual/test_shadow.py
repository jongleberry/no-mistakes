import pytest as pt
class TestCases:
    pytestmark = pt.mark.skip(reason="broken")
    def test_works(self): assert True
def test_feedback():
    pt = Client()
    pt.skip()
