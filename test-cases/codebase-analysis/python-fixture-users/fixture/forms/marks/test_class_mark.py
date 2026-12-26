import pytest


class TestClassMark:
    pytestmark = (pytest.mark.usefixtures("db"),)

    def test_one(self):
        assert True
