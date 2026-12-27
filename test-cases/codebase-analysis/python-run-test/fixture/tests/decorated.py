import unittest


def as_case(cls):
    return type(cls.__name__, (cls, unittest.TestCase), {})


@as_case
class Smoke:
    def runTest(self):
        pass
