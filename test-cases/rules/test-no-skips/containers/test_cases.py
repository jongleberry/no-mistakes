import unittest
import pytest
from unittest import IsolatedAsyncioTestCase
from django.test import TestCase
from helpers import skip

pytestmark = pytest.mark.skip
pytestmark = []

class Base(unittest.TestCase):
    pass

class Cases(Base):
    @unittest.skip("later")
    def test_first(self):
        self.assertTrue(ready())

    def test_second(self):
        self.assertTrue(ready())

class AsyncCases(IsolatedAsyncioTestCase):
    async def test_later(self):
        self.skipTest("later")

class TestExternal(TestCase):
    @unittest.skip("offline")
    def test_service(self):
        self.skipTest("offline")

class TestEnabled:
    pytestmark = pytest.mark.skip
    pytestmark = []
    def test_ready(self):
        assert ready()

@skip("local helper")
def test_local():
    assert active()

class Plain:
    pass

class Local(Plain):
    def test_helper(self):
        self.skipTest("unrelated")

class LocalAsync(AsyncCases):
    async def test_network(self):
        self.skipTest("network")

class TestMarked:
    pytestmark = []
    pytestmark: list = [pytest.mark.skip]
    def test_sync(self):
        assert sync()
