import unittest


class Base(unittest.TestCase):
    def __init_subclass__(cls):
        cls.test_added = lambda self: None


class TestChild(Base):
    pass
