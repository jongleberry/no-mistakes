import unittest


class BaseCase(unittest.TestCase):
    pass


class Runner:
    def runTest(self):
        pass


class Smoke(Runner, BaseCase):
    pass
