from unittest import skip
from tests.base import Harness as Imported
from .base import Harness
from lab.support import Fixture as External
import django.test as framework
from django.test import TestCase

class ViaPackage(Imported):
    @skip("package")
    def test_wait(self):
        pass

    def test_one(self):
        self.assertTrue(42)

    def test_two(self):
        self.assertTrue(42)

class Relative(Harness):
    @skip("relative")
    def test_wait(self):
        pass

class Direct(framework.SimpleTestCase):
    @skip("direct")
    def test_wait(self):
        pass

class Custom(External):
    @skip("custom")
    def test_wait(self):
        pass

    def test_upper(self):
        self.assertEqual("a".upper(), "A")

    def test_capital(self):
        self.assertEqual("a".upper(), "A")

class TestCase:
    pass

class Local(TestCase):
    @skip("local")
    def test_wait(self):
        pass
