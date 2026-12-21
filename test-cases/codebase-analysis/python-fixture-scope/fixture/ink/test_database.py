import pytest


def test_shared(database):
    assert database == "shared"


class TestLocal:
    @pytest.fixture
    def database(self):
        return "local"

    def test_local(self, database):
        assert database == "local"
