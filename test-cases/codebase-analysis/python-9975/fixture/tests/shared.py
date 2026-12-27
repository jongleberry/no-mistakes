from unittest import TestCase as Case


class Parent(Case):
    def test_inherited(self):
        assert True


class Checks:
    def test_mixin(self):
        assert True
