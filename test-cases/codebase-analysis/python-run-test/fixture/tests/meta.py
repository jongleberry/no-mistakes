import unittest


def as_case(name, bases, namespace):
    return type(name, (unittest.TestCase,), namespace)


class Smoke(metaclass=as_case):
    def runTest(self):
        pass
