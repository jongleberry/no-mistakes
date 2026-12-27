import unittest

class Shared(unittest.TestCase):
    def setUp(self):
        self.skipTest("no connection")

class Parent(Shared):
    def test_service(self):
        self.assertTrue(online())

class Child(Parent):
    @classmethod
    def setUpClass(cls):
        raise unittest.SkipTest("offline")

class Async(unittest.IsolatedAsyncioTestCase):
    async def asyncSetUp(self):
        self.skipTest("no network")

    async def asyncTearDown(self):
        raise unittest.SkipTest("closed")

    async def test_ready(self):
        self.assertTrue(ready())

class Ordinary(unittest.TestCase):
    async def asyncSetUp(self):
        self.skipTest("not an async case")

    def test_enabled(self):
        self.assertTrue(available())
