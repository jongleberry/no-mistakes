import unittest


class Base(unittest.TestCase):
    pass


Base.test_added = lambda self: None


class TestChild(Base):
    pass
