from unittest import TestCase, IsolatedAsyncioTestCase, skip as disabled


class Mixin:
    @disabled("offline")
    def test_inherited(self):
        assert 23 == 23

    def test_peer(self):
        assert 23 == 23


class Constructed:
    def __init__(self):
        pass


class Hidden:
    __test__ = False


class Configured:
    pass


class Standard(TestCase):
    pass


class Async(IsolatedAsyncioTestCase):
    pass
