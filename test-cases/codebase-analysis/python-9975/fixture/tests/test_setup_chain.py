"""Shared setup without any runnable cases."""

from unittest import TestCase


class Base(TestCase):
    """Set up the state inherited by the children."""

    def setUp(self):
        self.count = 0


class Intermediate(Base):
    pass


class TestChild(Intermediate):
    pass
