from unittest import TestCase


class Base(TestCase):
    @classmethod
    def setUpClass(cls):
        pass


class DbBase(Base):
    pass
