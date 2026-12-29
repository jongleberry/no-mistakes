from django.test import TestCase
from external import Mixin
from unittest import skip
from collection.bases import Imported, Skipped


class Local:
    def test_first(self):
        value = 1
        assert value > 0


class TestLocal(Local):
    def test_more(self):
        value = 1
        assert value > 0
        assert value < 3


class TestImported(Imported):
    def test_long(self):
        value = 2
        assert value > 0
        assert value < 4


class TestUnknown(Skipped, Mixin):
    pass


class Checks(TestCase, Mixin):
    @skip("local")
    def test_known(self):
        assert True


class TestSibling(Imported):
    def test_extra(self):
        value = 2
        assert value > 0
        assert value < 5
