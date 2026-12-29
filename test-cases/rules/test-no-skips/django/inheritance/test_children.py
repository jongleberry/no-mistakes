from unittest import skip
from inheritance.bases import Async, Configured, Constructed, Hidden, Mixin, Standard


class TestChild(Mixin):
    pass


class TestConstructed(Constructed):
    @skip("never constructed")
    def test_first(self):
        assert 31

    def test_second(self):
        assert 31


class TestHidden(Hidden):
    @skip("never visible")
    def test_first(self):
        assert 37

    def test_second(self):
        assert 37


class Checks(Configured):
    @skip("configured")
    def test_first(self):
        assert 41

    def test_second(self):
        assert 41


class SyncChecks(Standard):
    @skip("sync")
    def test_sync(self):
        assert 43


class AsyncChecks(Async):
    @skip("async")
    async def test_async(self):
        assert 47
