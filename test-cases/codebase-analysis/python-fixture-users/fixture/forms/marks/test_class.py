import pytest as pt


@pt.mark.usefixtures("db")
class TestClass:
    def test_one(self):
        assert True
