from unittest import TestCase


class Base(TestCase):
    def __init_subclass__(cls):
        cls.test_generated = lambda self: None
