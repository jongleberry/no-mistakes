import unittest


class Runner:
    def runTest(self):
        pass


Smoke = type("Smoke", (Runner, unittest.TestCase), {})
