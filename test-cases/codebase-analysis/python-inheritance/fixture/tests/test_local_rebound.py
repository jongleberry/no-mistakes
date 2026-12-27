import unittest


class Base(unittest.TestCase):
    pass


Base = type("Replacement", (Base,), {"test_added": lambda self: None})


class TestChild(Base):
    pass
